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

//! A section header's tooltip (`docs/gui.md`, The header's tooltip), to be read at a
//! glance: the tool's name, with a tag at the line's end saying where it works, what it
//! does in a line, when to reach for it in another and, under a hairline, a link to its
//! page in the Apertrust Guide. The section draws it ([`crate::components::Section::about`])
//! over its chevron, title and empty space, never its buttons.
//!
//! It is a tooltip, not a popover: it never takes the focus, and only its link takes a
//! click. It is an area on the tooltip layer, so the photo under it takes no click through
//! it. Its timing is its own, the tooltips' 0.6 s at rest, a sweep down the headers showing
//! each at once, and 0.4 s of staying after the pointer leaves its header, and while the
//! pointer is in it, so the link can be reached. Its place too: beside the Tools panel over
//! the photo, level with the header, or under the header inside the panel where the window
//! leaves too little room.

use egui::epaint::RectShape;
use egui::text::LayoutJob;
use egui::{
    Color32, ColorImage, FontFamily, FontId, Galley, Id, Order, Rect, Role, Sense, Stroke,
    StrokeKind, TextFormat, TextureHandle, TextureOptions, Ui, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

use crate::i18n::Args;
use crate::icons::Kept;
use crate::tool_photos::{Shows, ToolPhoto};
use crate::{Icon, Theme, Translator, fonts, popup};

/// What a section's header tooltip says, every word translated.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct About {
    /// What the tool does, one line, two in a longer language.
    pub what: String,
    /// When to reach for it, one line, two in a longer language.
    pub when: String,
    /// Where the tool works; none for a utility.
    pub tag: Option<AboutTag>,
    /// Whether the tool has a page in the Guide, which the tooltip's link opens.
    pub guide: bool,
    /// The photo under what the tool does, for a processing tool that has one. It is silent
    /// to a screen reader.
    pub photo: Option<ToolPhoto>,
}

/// The pill at the right end of the name line: where a tool works, in the words Curves and
/// Levels use for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AboutTag {
    pub text: String,
    pub tint: Tint,
}

/// The tint of a tag, one for each place a tool works.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tint {
    /// The camera's raw data.
    Raw,
    /// The light as captured.
    Scene,
    /// From the light as captured to the finished picture.
    SceneToDisplay,
    /// The finished picture.
    Display,
}

impl About {
    /// What screen readers hear as the header's description: the tooltip's words a line
    /// each, what it does, when to reach for it, the tag and the link; the name, `cut`, only
    /// where the header cuts it, which has said it otherwise. The photo is silent.
    pub(super) fn said(&self, tr: &Translator, title: &str, cut: bool) -> String {
        let mut lines = Vec::new();
        if cut {
            lines.push(title.to_owned());
        }
        lines.push(self.what.clone());
        lines.push(self.when.clone());
        if let Some(tag) = &self.tag {
            lines.push(tag.text.clone());
        }
        if self.guide {
            lines.push(link_words(tr, title));
        }
        lines.join("\n")
    }
}

/// The link's words, "‹Tool› in the Guide".
fn link_words(tr: &Translator, title: &str) -> String {
    let mut args = Args::new();
    args.set("tool", title.to_owned());
    tr.text_with("section-about-guide", Some(&args))
}

/// This tooltip's own delay at rest, in seconds, the wireframe's tooltips' 0.6 s; egui's
/// own tooltips, which the rest of the app draws, keep egui's 0.5 s, left as it is.
const DELAY: f64 = 0.6;
/// This tooltip's own sweep: how soon after one header's tooltip goes the next header's
/// shows at once.
const SWEEP: f64 = 0.4;

/// How long the tooltip stays after the pointer has left its header, long enough to cross
/// the gap to it, and again after the pointer has left it.
const LINGER: f64 = 0.4;
/// How many pixels wide the gradient of the tag that runs from one tint to the other is
/// made, a texture the tag's rounded rectangle is filled from.
const GRADIENT: usize = 64;

/// Where the [`Timing`] is kept.
fn state_id() -> Id {
    Id::unique("apertrust-ui section header tooltip")
}

/// Which header's tooltip waits or shows, for the whole window: one at a time.
#[derive(Clone, Copy, Debug, Default)]
struct Timing {
    /// The pass the claims below are of.
    pass: u64,
    /// The header that asks for its tooltip in that pass, and how: 2 under the pointer, 1
    /// with the keyboard's focus; the pointer's wins. Whether something hid it as it asked,
    /// as a press on the header the pointer has just reached, which carries over to its
    /// becoming the target.
    claim: Option<(u8, Id, bool)>,
    /// The header whose tooltip waits or shows: the claim of the pass before.
    target: Option<Id>,
    /// Whether it is the pointer's, which must rest, rather than the focus's.
    pointer: bool,
    /// How it claimed it: 2 the pointer, 1 the focus, 0 for no target.
    how: u8,
    /// When it became the target.
    since: f64,
    shown: bool,
    /// Hidden by a click, a key, a scroll, a drag, the peek or a menu, until the target
    /// changes.
    dismissed: bool,
    /// When a shown tooltip last went because its header was left.
    left: Option<f64>,
    /// When the target's header first stopped asking for its tooltip, where it has.
    gone: Option<f64>,
    /// The header the pointer has left, whose tooltip stays until the pointer has been out
    /// of both for [`LINGER`], and when the pointer was last in either.
    linger: Option<(Id, f64)>,
    /// The tooltip as it was last drawn, in which pass, and where.
    drawn: Option<(u64, Rect)>,
}

/// How the header asks for its tooltip this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Asked {
    No,
    /// Under the pointer.
    Pointer,
    /// With the keyboard's focus; `arrived` in the frame the focus reached it.
    Focus {
        arrived: bool,
    },
}

/// What hid a header's tooltip this frame ([`dismissed`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(super) struct Dismissed {
    /// A key pressed.
    pub key: bool,
    /// Anything else: a press, a scroll, a drag, a menu open, the peek keys held.
    pub other: bool,
}

/// Whether the header `id` shows its tooltip this frame: after [`DELAY`] at rest, at once
/// within [`SWEEP`] of another's going, never once `dismiss` has held since it asked,
/// but for the key that brought the keyboard's focus to it, Tab or Shift+Tab, which egui
/// may report in the same pass as the focus. Asks for the frame that shows it.
pub(super) fn shows(ui: &Ui, id: Id, asked: Asked, dismiss: Dismissed) -> bool {
    let ctx = ui.ctx();
    let key = state_id();
    let now = ctx.input(|i| i.time);
    let pass = ctx.cumulative_pass_nr();
    let mut s: Timing = ctx.data(|d| d.get_temp(key)).unwrap_or_default();
    if s.pass != pass {
        // A claim counts only from the pass just before: after a pass that drew no header,
        // the target is given up as if its header had been left.
        let next = s.claim.take().filter(|_| s.pass + 1 == pass);
        let next_id = next.map(|(_, id, _)| id);
        if next_id != s.target {
            if let Some(left) = s.target {
                s.left = if s.shown && !s.dismissed {
                    Some(now)
                } else if s.dismissed {
                    None
                } else {
                    s.left
                };
                // The pointer leaving a header it showed for: the tooltip stays to be
                // reached.
                if s.shown && !s.dismissed && s.pointer {
                    s.linger = Some((left, s.gone.unwrap_or(now)));
                }
            }
            // Back on the header whose tooltip stays: it is there still. Another header
            // under the pointer takes over from it.
            let returned = next_id.is_some() && s.linger.map(|(held, _)| held) == next_id;
            if returned || next.is_some_and(|(how, _, _)| how == 2) {
                s.linger = None;
            }
            s.gone = None;
            s.target = next_id;
            s.pointer = next.is_some_and(|(how, _, _)| how == 2);
            s.how = next.map_or(0, |(how, _, _)| how);
            s.since = now;
            s.shown = returned;
            s.dismissed = next.is_some_and(|(_, _, dismissed)| dismissed);
        }
        // A stay ends [`LINGER`] after the pointer left it, whichever header is drawn
        // first, and whether its own header is drawn still or a tab switch took it away.
        if s.linger
            .is_some_and(|(_, since)| now - since >= LINGER && !pointer_in(ctx, &s))
        {
            s.linger = None;
        }
        s.pass = pass;
    }
    let how = match asked {
        Asked::No => 0,
        Asked::Focus { .. } => 1,
        Asked::Pointer => 2,
    };
    if how > 0 && s.claim.is_none_or(|(best, _, _)| how > best) {
        // A header keeps its tooltip from the key that moved the focus to it, in the frame
        // the focus arrives; any other key hides it, in any other frame, as it does under
        // the pointer.
        let brought = asked == Asked::Focus { arrived: true };
        let hid = dismiss.other || (dismiss.key && !brought);
        s.claim = Some((how, id, hid && s.target != Some(id)));
    }
    if how > s.how && s.target != Some(id) {
        // It takes the target over on the next frame, which may otherwise wait for the
        // pointer to move; a claim weaker than the target's waits for it to end.
        ctx.request_repaint();
    }
    let mut show = false;
    if s.target == Some(id) && how == 0 {
        // Its header no longer asks: the next frame gives the target up, or to another. One
        // the pointer left is shown until then, and stays after ([`LINGER`]).
        if dismiss.key || dismiss.other {
            s.dismissed = true;
            s.left = None;
        }
        s.gone.get_or_insert(now);
        show = s.shown && !s.dismissed && s.pointer;
        ctx.request_repaint();
    } else if s.target == Some(id) {
        s.gone = None;
        if dismiss.key || dismiss.other {
            s.dismissed = true;
            s.left = None;
        }
        let swept = s.pointer && s.left.is_some_and(|left| s.since - left <= SWEEP);
        let rest = if s.pointer {
            (now - s.since).min(ctx.input(|i| f64::from(i.pointer.time_since_last_movement())))
        } else {
            now - s.since
        };
        let ready = s.shown || swept || rest >= DELAY;
        // Another header's stays until the pointer has gone from it; the frame it ends in is
        // asked for, as the header that stays may be drawn no more.
        let blocked = s.linger.filter(|(held, _)| *held != id);
        if let Some((_, since)) = blocked {
            ctx.request_repaint_after_secs((LINGER - (now - since)).max(0.0) as f32);
        }
        let blocked = blocked.is_some();
        if !s.dismissed && !blocked {
            if ready {
                s.shown = true;
                show = true;
            } else {
                ctx.request_repaint_after_secs((DELAY - rest) as f32);
            }
        }
    } else if let Some((_, since)) = s.linger.filter(|(held, _)| *held == id) {
        // The pointer has left its header: it stays for [`LINGER`], and while the pointer
        // is in it, until a click elsewhere, a scroll or a key takes it away.
        if dismiss.key || dismiss.other {
            s.linger = None;
        } else if pointer_in(ctx, &s) {
            s.linger = Some((id, now));
            show = true;
        } else if now - since < LINGER {
            show = true;
            ctx.request_repaint_after_secs((LINGER - (now - since)) as f32);
        } else {
            s.linger = None;
        }
    }
    ctx.data_mut(|d| d.insert_temp(key, s));
    show
}

/// Whether the pointer is over the tooltip as it was drawn in the pass before.
fn pointer_in(ctx: &egui::Context, s: &Timing) -> bool {
    let Some((pass, rect)) = s.drawn else {
        return false;
    };
    pass + 2 >= ctx.cumulative_pass_nr()
        && ctx
            .input(|i| i.pointer.hover_pos())
            .is_some_and(|at| rect.contains(at))
}

/// What this frame hides a header's tooltip with: a key, or a press, a scroll, a drag, a
/// menu open, or `peek`, the peek keys held.
pub(super) fn dismissed(ui: &Ui, peek: bool) -> Dismissed {
    let ctx = ui.ctx();
    // A press on the tooltip itself, its link, is no click elsewhere.
    let inside = ctx
        .data(|d| d.get_temp::<Timing>(state_id()))
        .is_some_and(|s| pointer_in(ctx, &s));
    let (key, input) = ctx.input(|i| {
        let key = i
            .events
            .iter()
            .any(|event| matches!(event, egui::Event::Key { pressed: true, .. }));
        let other = (i.pointer.any_pressed() && !inside)
            || i.smooth_scroll_delta() != egui::Vec2::ZERO
            || i.events
                .iter()
                .any(|event| matches!(event, egui::Event::MouseWheel { .. }));
        (key, other)
    });
    let other =
        input || peek || ctx.dragged_id().is_some() || popup::any_open(ctx) || ctx.any_popup_open();
    Dismissed { key, other }
}

/// A photo laid out: its texture, its height at the tooltip's width, and what is drawn on it.
struct PhotoLaid {
    texture: TextureHandle,
    height: f32,
    marks: Marks,
}

/// What a photo has drawn over it, by what the tool shows ([`Shows`]).
enum Marks {
    /// Nothing.
    None,
    /// Two labels in the bottom corners, left and right.
    Labels(Arc<Galley>, Arc<Galley>),
    /// The round badge of a quarter turn at the top right.
    Turn,
}

/// What [`paint`] has laid out before it draws: the words as galleys and the height they
/// and their gaps make.
struct Laid {
    name: Arc<Galley>,
    /// The tag, its tint, its words and its width, and whether it is on the name's line.
    tag: Option<(Tint, Arc<Galley>, f32)>,
    together: bool,
    what: Arc<Galley>,
    photo: Option<PhotoLaid>,
    when: Arc<Galley>,
    /// The link, laid out, and its words.
    link: Option<(Arc<Galley>, String)>,
    height: f32,
}

/// Paints `about` for the header `header`, its name first, in the area its id names:
/// beside the panel the header spans, on the side with more room, level with the header;
/// where that side has less than `about.room`, under the header inside the panel, or over
/// it near the window's foot. Kept inside the window. Its sizes are the theme's
/// (`Theme::about`, the spacing scale). Says whether its link was clicked.
pub(super) fn paint(ui: &Ui, id: Id, about: &About, title: &str, header: Rect) -> bool {
    let ctx = ui.ctx();
    let t = crate::theme(ctx);
    let a = &t.about;
    let screen = ctx.content_rect();
    let edge = t.spacing.m;
    let before = header.left() - screen.left();
    let after = screen.right() - header.right();
    let room = before.max(after);
    let beside = room >= a.room;
    // Inside the panel it is the panel's width less the gaps, as wide as it is beside the
    // panel at most: a wide panel gets no larger tooltip or photo.
    let width = if beside {
        a.width
    } else {
        (header.width() - 2.0 * a.inside)
            .min(a.width)
            .max(2.0 * a.padding_x + 1.0)
    };
    let laid = lay_out(ctx, &t, about, title, (width - 2.0 * a.padding_x).max(1.0));
    let height = laid.height;

    let rect = if beside {
        let x = if before >= after {
            header.left() - edge - width
        } else {
            header.right() + edge
        };
        let y = header
            .top()
            .min(screen.bottom() - edge - height)
            .max(screen.top() + edge);
        Rect::from_min_size(pos2(x, y), vec2(width, height))
    } else {
        let below = header.bottom() + a.inside;
        let y = if below + height > screen.bottom() - edge {
            (header.top() - a.inside - height).max(screen.top() + edge)
        } else {
            below
        };
        Rect::from_min_size(pos2(header.left() + a.inside, y), vec2(width, height))
    };
    let rect = Rect::from_min_size(rect.min.round(), rect.size());
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| {
        let mut s: Timing = d.get_temp(state_id()).unwrap_or_default();
        s.drawn = Some((pass, rect));
        d.insert_temp(state_id(), s);
    });

    egui::Area::new(id.with("about"))
        .order(Order::Tooltip)
        .fixed_pos(rect.min)
        .constrain(false)
        .movable(false)
        .show(ctx, |ui| {
            // The whole of it takes a click, so none reaches the photo under it, and is no
            // stop for the keyboard.
            ui.allocate_rect(rect, Sense::CLICK);
            draw(ui, &t, id, laid, rect)
        })
        .inner
}

/// Lays the words out for a tooltip `inner` points wide between its paddings.
fn lay_out(ctx: &egui::Context, t: &Theme, about: &About, title: &str, inner: f32) -> Laid {
    let a = &t.about;
    let tr = crate::translator(ctx);
    let wrapped = |text: &str, font: FontId, colour: Color32, line: f32, width: f32| {
        let mut job = LayoutJob::default();
        job.append(
            text,
            0.0,
            TextFormat {
                font_id: font,
                color: colour,
                line_height: Some(line),
                ..Default::default()
            },
        );
        job.wrap.max_width = width;
        ctx.fonts_mut(|f| f.layout_job(job))
    };
    let medium = FontFamily::Name(fonts::MEDIUM.into());
    let small = || FontId::proportional(t.text.small);
    let name_font = FontId::new(t.text.body, medium.clone());
    let alone = wrapped(
        title,
        name_font.clone(),
        t.colors.text_strong,
        a.name_line,
        f32::INFINITY,
    );
    let tag = about.tag.as_ref().map(|tag| {
        let text = match tag.tint {
            Tint::Raw => t.colors.about_tag_raw_text,
            Tint::Scene => t.colors.about_tag_scene_text,
            Tint::SceneToDisplay => t.colors.about_tag_scene_to_display_text,
            Tint::Display => t.colors.about_tag_display_text,
        };
        // One line, elided with … where the tag is wider than the tooltip's content, so the
        // pill never passes its edge.
        let mut job = LayoutJob::simple(
            tag.text.clone(),
            FontId::new(t.text.caption, medium),
            text,
            f32::INFINITY,
        );
        job.wrap.max_width = (inner - 2.0 * a.tag_padding_x).max(1.0);
        job.wrap.max_rows = 1;
        job.wrap.break_anywhere = true;
        job.wrap.overflow_character = Some('…');
        if let Some(section) = job.sections.first_mut() {
            section.format.line_height = Some(a.tag_height);
        }
        let words = ctx.fonts_mut(|f| f.layout_job(job));
        let width = (words.size().x + 2.0 * a.tag_padding_x).ceil().min(inner);
        (tag.tint, words, width)
    });
    // On the name's line where both fit, else the name wraps and the tag has a line of its
    // own under it, still at the right.
    let together = tag
        .as_ref()
        .is_none_or(|(_, _, width)| alone.size().x + t.spacing.m + width <= inner);
    let name = if alone.size().x <= inner {
        alone
    } else {
        wrapped(title, name_font, t.colors.text_strong, a.name_line, inner)
    };
    let what = wrapped(&about.what, small(), t.colors.text_strong, a.line, inner);
    let when = wrapped(&about.when, small(), t.colors.text_secondary, a.line, inner);
    let photo = about
        .photo
        .and_then(|photo| photo.texture(ctx).map(|texture| (photo.shows, texture)))
        .map(|(shows, texture)| {
            let label = |key: &str| {
                wrapped(
                    &tr.text(key),
                    FontId::proportional(a.label_text),
                    t.colors.about_photo_label_text,
                    a.label_line,
                    f32::INFINITY,
                )
            };
            let marks = match shows {
                Shows::Split => {
                    Marks::Labels(label("section-about-before"), label("section-about-after"))
                }
                Shows::Mosaic => {
                    Marks::Labels(label("section-about-mosaic"), label("section-about-after"))
                }
                Shows::Turn => Marks::Turn,
                Shows::Photo => Marks::None,
            };
            PhotoLaid {
                texture,
                height: (inner * a.photo_height / a.photo_width).round(),
                marks,
            }
        });
    let link = about.guide.then(|| {
        let words = link_words(&tr, title);
        let galley = wrapped(
            &words,
            small(),
            t.colors.accent_text,
            a.line,
            (inner - a.link_icon - a.link_icon_gap).max(1.0),
        );
        (galley, words)
    });

    let mut height = a.padding_top + name.size().y;
    if let Some((_, words, _)) = tag.as_ref().filter(|_| !together) {
        height += t.spacing.xs + words.size().y;
    }
    height += a.what_gap + what.size().y;
    if let Some(photo) = &photo {
        height += a.photo_gap + photo.height;
    }
    if !about.when.is_empty() {
        height += if photo.is_some() {
            a.when_gap
        } else {
            a.what_gap
        } + when.size().y;
    }
    if let Some((link, _)) = &link {
        height += a.link_gap + a.rule + a.link_top + link.size().y;
    }
    height += a.padding_bottom;
    Laid {
        name,
        tag,
        together,
        what,
        photo,
        when,
        link,
        height,
    }
}

/// Draws the laid-out tooltip in `rect`, top to bottom, as [`lay_out`] counted its height.
/// Says whether its link was clicked.
fn draw(ui: &mut Ui, t: &Theme, id: Id, laid: Laid, rect: Rect) -> bool {
    let a = &t.about;
    let painter = ui.painter().clone();
    paint_frame(&painter, rect, t);
    let x = rect.left() + a.padding_x;
    let right = rect.right() - a.padding_x;
    let mut y = rect.top() + a.padding_top;

    let name_top = y;
    y += laid.name.size().y;
    painter.galley(pos2(x, name_top), laid.name, t.colors.text_strong);
    if let Some((tint, words, width)) = laid.tag {
        let top = if laid.together {
            name_top
        } else {
            y += t.spacing.xs;
            let top = y;
            y += words.size().y;
            top
        };
        let pill = Rect::from_min_size(pos2(right - width, top), vec2(width, words.size().y));
        paint_tag(&painter, t, pill, tint, words);
    }
    y += a.what_gap;
    y += laid.what.size().y;
    painter.galley(
        pos2(x, y - laid.what.size().y),
        laid.what,
        t.colors.text_strong,
    );
    let has_photo = laid.photo.is_some();
    if let Some(photo) = laid.photo {
        y += a.photo_gap;
        let frame = Rect::from_min_max(pos2(x, y), pos2(right, y + photo.height));
        y += photo.height;
        paint_photo(&painter, t, frame, photo);
    }
    if !laid.when.text().is_empty() {
        y += if has_photo { a.when_gap } else { a.what_gap };
        y += laid.when.size().y;
        painter.galley(
            pos2(x, y - laid.when.size().y),
            laid.when,
            t.colors.text_secondary,
        );
    }

    let Some((link, words)) = laid.link else {
        return false;
    };
    y += a.link_gap;
    painter.hline(
        rect.left() + a.padding_x..=right,
        y + a.rule / 2.0,
        Stroke::new(a.rule, t.colors.about_rule),
    );
    y += a.rule + a.link_top;
    let row = link.size().y;
    let text_at = x + a.link_icon + a.link_icon_gap;
    let hit = Rect::from_min_size(pos2(x, y), vec2(text_at - x + link.size().x, row));
    let response = ui.interact(hit, id.with("about guide"), Sense::CLICK);
    response.widget_info(|| WidgetInfo::labeled(Role::Link, true, &words));
    Icon::Learn.paint(
        &painter,
        Rect::from_center_size(
            pos2(x + a.link_icon / 2.0, y + row / 2.0),
            vec2(a.link_icon, a.link_icon),
        ),
        t.colors.accent_text,
    );
    let size = link.size();
    painter.galley(pos2(text_at, y), link, t.colors.accent_text);
    if response.hovered() {
        painter.hline(
            text_at..=text_at + size.x,
            y + row - 2.0,
            Stroke::new(1.0, t.colors.accent_text),
        );
    }
    response.clicked()
}

/// A tool's photo in `frame`, rounded, and what its tool shows over it.
fn paint_photo(painter: &egui::Painter, t: &Theme, frame: Rect, photo: PhotoLaid) {
    let a = &t.about;
    painter.add(
        RectShape::filled(frame, a.photo_radius, Color32::WHITE).with_texture(
            photo.texture.id(),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        ),
    );
    match photo.marks {
        Marks::None => {}
        Marks::Labels(left, right) => {
            for (words, at_left) in [(left, true), (right, false)] {
                let size = vec2(words.size().x + 2.0 * a.label_padding_x, a.label_line);
                let x = if at_left {
                    frame.left() + a.label_inset
                } else {
                    frame.right() - a.label_inset - size.x
                };
                let pill =
                    Rect::from_min_size(pos2(x, frame.bottom() - a.label_inset - size.y), size);
                painter.rect_filled(pill, a.label_radius, t.colors.about_photo_label);
                painter.galley(
                    pill.center() - words.size() / 2.0,
                    words,
                    t.colors.about_photo_label_text,
                );
            }
        }
        Marks::Turn => {
            let centre = pos2(
                frame.right() - a.badge_inset - a.badge / 2.0,
                frame.top() + a.badge_inset + a.badge / 2.0,
            );
            painter.circle_filled(centre, a.badge / 2.0, t.colors.about_photo_label);
            Icon::RotateRight.paint(
                painter,
                Rect::from_center_size(centre, vec2(a.badge_icon, a.badge_icon)),
                t.colors.about_photo_label_text,
            );
        }
    }
}

/// A tag's pill: its tint's fill, or for the tag that runs from one place to the other the
/// two running into each other, and its words in the middle.
fn paint_tag(painter: &egui::Painter, t: &Theme, pill: Rect, tint: Tint, words: Arc<Galley>) {
    let c = &t.colors;
    let fill = match tint {
        Tint::Raw => c.about_tag_raw,
        Tint::Scene => c.about_tag_scene,
        Tint::Display => c.about_tag_display,
        Tint::SceneToDisplay => Color32::WHITE,
    };
    let mut shape = RectShape::filled(pill, t.about.tag_radius, fill);
    if tint == Tint::SceneToDisplay {
        let texture = gradient(painter.ctx(), c.about_tag_scene, c.about_tag_display);
        shape = shape.with_texture(
            texture.id(),
            Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)),
        );
    }
    painter.add(shape);
    painter.galley(pill.center() - words.size() / 2.0, words, Color32::WHITE);
}

/// A texture of the colours `from` to `to`, left to right, for a rounded rectangle to be
/// filled from, made again with the display transform.
fn gradient(ctx: &egui::Context, from: Color32, to: Color32) -> TextureHandle {
    let id = Id::unique("apertrust-ui about gradients");
    let key = (from, to);
    if let Some(texture) = Kept::get(ctx, id, &key) {
        return texture;
    }
    let pixels = (0..GRADIENT)
        .map(|at| from.lerp_to_gamma(to, at as f32 / (GRADIENT - 1) as f32))
        .collect();
    let texture = ctx.load_texture(
        "about tag gradient",
        ColorImage::new([GRADIENT, 1], pixels),
        TextureOptions::LINEAR,
    );
    Kept::insert(ctx, id, key, texture.clone());
    texture
}

/// The tooltip's ground: `raised`, the menus' edge and shadow, the popups' radius.
fn paint_frame(painter: &egui::Painter, rect: Rect, t: &Theme) {
    let shadow = egui::Shadow {
        offset: t.elevation.shadow_offset,
        blur: t.elevation.shadow_blur,
        spread: t.elevation.shadow_spread,
        color: t.colors.menu_shadow,
    };
    painter.add(shadow.as_shape(rect, t.shape.popup_radius));
    painter.rect(
        rect,
        t.shape.popup_radius,
        t.colors.raised,
        Stroke::new(t.shape.popup_hairline, t.colors.menu_edge),
        StrokeKind::Inside,
    );
}

#[cfg(test)]
mod tests {
    use egui::{Context, Id, RawInput};

    use super::{Asked, Dismissed, shows};

    /// Runs one frame at `time`, the header `id` asking as `asked`, with a press hiding it
    /// where `pressed`, and gives whether its tooltip shows.
    fn frame(ctx: &Context, time: f64, id: Id, asked: Asked, pressed: bool) -> bool {
        let dismiss = Dismissed {
            key: false,
            other: pressed,
        };
        let mut shown = false;
        let input = RawInput {
            time: Some(time),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |ui| shown = shows(ui, id, asked, dismiss));
        // The font atlas's first upload, which no renderer takes here.
        output.textures_delta.clear();
        shown
    }

    /// Runs one frame at `time` that draws no header.
    fn idle(ctx: &Context, time: f64) {
        let input = RawInput {
            time: Some(time),
            ..RawInput::default()
        };
        let mut output = ctx.run_ui(input, |_| {});
        output.textures_delta.clear();
    }

    /// A header hidden by a press, drawn again after a pass that drew no header (another
    /// tab, say) with the pointer still over it, is a new target: it shows after the delay.
    #[test]
    fn a_pass_with_no_header_gives_the_target_up() {
        let ctx = Context::default();
        let id = Id::unique("header");
        // It asks, becomes the target, and shows after the delay.
        assert!(!frame(&ctx, 0.0, id, Asked::Pointer, false));
        assert!(!frame(&ctx, 0.1, id, Asked::Pointer, false));
        assert!(
            frame(&ctx, 1.2, id, Asked::Pointer, false),
            "not shown at first"
        );
        // A press hides it.
        assert!(!frame(&ctx, 1.3, id, Asked::Pointer, true));
        assert!(!frame(&ctx, 1.4, id, Asked::Pointer, false));
        // A pass with no header, then the header again under the pointer.
        idle(&ctx, 1.5);
        assert!(!frame(&ctx, 1.6, id, Asked::Pointer, false));
        assert!(!frame(&ctx, 1.7, id, Asked::Pointer, false));
        assert!(
            frame(&ctx, 2.8, id, Asked::Pointer, false),
            "kept hidden by a stale claim"
        );
    }

    /// A press on the frame the pointer reaches a header, before it is the target, hides
    /// its tooltip as one after would, until the pointer leaves.
    #[test]
    fn a_press_as_the_pointer_arrives_hides_it_until_it_leaves() {
        let ctx = Context::default();
        let id = Id::unique("header");
        assert!(!frame(&ctx, 0.0, id, Asked::Pointer, true));
        for time in [0.25, 0.5, 1.0, 2.0] {
            assert!(
                !frame(&ctx, time, id, Asked::Pointer, false),
                "shown at {time}"
            );
        }
        // Left, then back: it shows after the delay.
        assert!(!frame(&ctx, 2.1, id, Asked::No, false));
        assert!(!frame(&ctx, 2.2, id, Asked::No, false));
        assert!(!frame(&ctx, 2.3, id, Asked::Pointer, false));
        assert!(!frame(&ctx, 2.4, id, Asked::Pointer, false));
        assert!(
            frame(&ctx, 3.5, id, Asked::Pointer, false),
            "not back after leaving"
        );
    }
}
