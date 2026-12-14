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

//! Learn's panel (decision 97; `docs/gui.md`, Learn): the Apertrust Guide's main places,
//! hung under the Toolbar's Learn, its end edge on the button's, as a Toolbar item's list
//! hangs. Two columns and a footer of links, each a [`LearnLink`] the app hands it: on the
//! left what a person came to do, on the right where the Guide's main places are, a
//! group's tiles as a grid. It knows nothing of the Guide: a link chosen is reported by
//! its id, and the app opens its page.
//!
//! It is richer than a menu, so it is drawn on every platform, never the popup service's.
//! While it is open it takes its keys before the frame, as a drawn popup does: the arrows,
//! Tab, Enter, Space and Esc. It opens with its first link focused; the arrows walk the
//! links in reading order, the tiles as a grid, and the footer's from side to side; Tab
//! goes to the next column or the footer; Enter or Space opens the link focused. Esc, a
//! press outside it or a link chosen closes it, and a frame that does not draw it.

use egui::accesskit::Role;
use egui::text::LayoutJob;
use egui::{
    Align, Area, Context, Event, FontFamily, FontId, Frame, Id, Key, Layout, Modifiers, Order,
    RawInput, Rect, Response, Sense, Stroke, Ui, UiBuilder, Vec2, WidgetInfo, pos2, vec2,
};

use super::{focus_ring_centred, group_label_text, truncated};
use crate::Tip as _;
use crate::{Icon, Theme, fonts, theme};

/// How many tiles a row of a group's grid holds.
const ACROSS: usize = 4;

/// One link of the panel: an icon, its words and, for a few, a second line under them.
#[derive(Clone, Debug, PartialEq)]
pub struct LearnLink {
    id: String,
    icon: Icon,
    title: String,
    detail: Option<String>,
    why: Option<String>,
    strong: bool,
}

impl LearnLink {
    /// The link `id`, which choosing it reports, drawn as `icon` and `title`, translated.
    pub fn new(id: impl Into<String>, icon: Icon, title: impl Into<String>) -> Self {
        LearnLink {
            id: id.into(),
            icon,
            title: title.into(),
            detail: None,
            why: None,
            strong: false,
        }
    }

    /// A second line under its words, translated, in the small text: what the page holds,
    /// "From a raw to a finished photo". Its description to screen readers.
    pub fn detail(mut self, detail: impl Into<String>) -> Self {
        self.detail = Some(detail.into());
        self
    }

    /// Drawn disabled, saying `why` in its tooltip and to screen readers, translated; the
    /// keys pass it by.
    pub fn disabled(mut self, why: impl Into<String>) -> Self {
        self.why = Some(why.into());
        self
    }

    /// Its words in Medium and its icon in the accent's text colour: the footer's Apertrust
    /// Guide, the panel's way to the Guide as a whole.
    pub fn strong(mut self) -> Self {
        self.strong = true;
        self
    }

    fn enabled(&self) -> bool {
        self.why.is_none()
    }
}

/// A group of a column: its title over its links, then its tiles, four a row.
#[derive(Clone, Debug, PartialEq)]
pub struct LearnGroup {
    title: String,
    links: Vec<LearnLink>,
    tiles: Vec<LearnLink>,
}

impl LearnGroup {
    /// The group titled `title`, translated, holding `links`, one a line.
    pub fn new(title: impl Into<String>, links: Vec<LearnLink>) -> Self {
        LearnGroup {
            title: title.into(),
            links,
            tiles: Vec::new(),
        }
    }

    /// `tiles` after its links, as a grid: an icon over a word each.
    pub fn tiles(mut self, tiles: Vec<LearnLink>) -> Self {
        self.tiles = tiles;
        self
    }
}

/// Learn's panel: what it holds, built each frame from the app's links.
#[derive(Clone, Debug, PartialEq)]
pub struct Learn {
    name: String,
    left: Vec<LearnGroup>,
    right: Vec<LearnGroup>,
    footer: Vec<LearnLink>,
    note: String,
}

/// Where a link stands, for the keys.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    Left,
    Right,
    /// A tile of the right column's grid, by its place in it.
    Tile(usize),
    Footer,
}

impl Part {
    /// The stop Tab moves among: a column, or the footer.
    fn column(self) -> usize {
        match self {
            Part::Left => 0,
            Part::Right | Part::Tile(_) => 1,
            Part::Footer => 2,
        }
    }
}

/// A link the keys can reach, in reading order.
#[derive(Clone, Debug)]
struct Stop {
    part: Part,
    widget: Id,
    link: String,
}

/// What a drawing of the panel gave: the links the keys reach, and the one clicked.
#[derive(Default)]
struct Drawn {
    stops: Vec<Stop>,
    chosen: Option<String>,
}

/// The panel's state, in egui's memory while it is open.
#[derive(Clone, Debug, Default)]
struct Open {
    /// Its first link still to be given the focus.
    first: bool,
    /// What had the focus as it opened, which gets it back as it closes by the keys or a
    /// choice.
    restore: Option<Id>,
    /// The pass it was last drawn in.
    drawn: u64,
    /// The keys taken for it before this frame, pressed, in order.
    keys: Vec<(Key, Modifiers)>,
}

/// The keys the panel takes while it is open.
const KEYS: [Key; 8] = [
    Key::ArrowUp,
    Key::ArrowDown,
    Key::ArrowLeft,
    Key::ArrowRight,
    Key::Tab,
    Key::Enter,
    Key::Space,
    Key::Escape,
];

fn open_id() -> Id {
    Id::unique("apertrust-ui learn")
}

fn get(ctx: &Context) -> Option<Open> {
    ctx.data(|d| d.get_temp::<Open>(open_id()))
}

fn put(ctx: &Context, open: Option<Open>) {
    ctx.data_mut(|d| match open {
        Some(open) => {
            d.insert_temp(open_id(), open);
        }
        None => d.remove::<Open>(open_id()),
    });
}

/// The plugin that gives the open panel its keys before each frame, so the app's actions
/// never see them.
struct LearnKeys;

impl egui::plugin::Plugin for LearnKeys {
    fn debug_name(&self) -> &'static str {
        "apertrust learn"
    }

    fn input_hook(&mut self, ctx: &Context, input: &mut RawInput) {
        let Some(mut open) = get(ctx) else {
            return;
        };
        // The pass about to run is the one after the last completed: a panel the last one
        // did not draw is closed.
        if open.drawn + 1 < ctx.cumulative_pass_nr() {
            put(ctx, None);
            return;
        }
        let (mine, others) = std::mem::take(&mut input.events)
            .into_iter()
            .partition::<Vec<_>, _>(is_ours);
        input.events = others;
        open.keys
            .extend(mine.into_iter().filter_map(|event| match event {
                Event::Key {
                    key,
                    pressed: true,
                    modifiers,
                    ..
                } => Some((key, modifiers)),
                _ => None,
            }));
        put(ctx, Some(open));
    }
}

/// Whether `event` is one of the panel's keys: pressed or let go, with no modifier but
/// Shift, Tab's.
fn is_ours(event: &Event) -> bool {
    match event {
        Event::Key { key, modifiers, .. } => {
            KEYS.contains(key) && !(modifiers.ctrl || modifiers.command || modifiers.alt)
        }
        Event::Text(text) => text == " ",
        _ => false,
    }
}

impl Learn {
    /// The panel, named `name` to screen readers, translated: the action's words.
    pub fn new(name: impl Into<String>) -> Self {
        Learn {
            name: name.into(),
            left: Vec::new(),
            right: Vec::new(),
            footer: Vec::new(),
            note: String::new(),
        }
    }

    /// The left column's groups, what a person came to do.
    pub fn left(mut self, groups: Vec<LearnGroup>) -> Self {
        self.left = groups;
        self
    }

    /// The right column's groups, where the Guide's main places are.
    pub fn right(mut self, groups: Vec<LearnGroup>) -> Self {
        self.right = groups;
        self
    }

    /// The footer's links, at its start, and `note` at its end, translated: "Opens in your
    /// browser", said once for every link.
    pub fn footer(mut self, links: Vec<LearnLink>, note: impl Into<String>) -> Self {
        self.footer = links;
        self.note = note.into();
        self
    }

    /// Opens it, from the next [`show`](Self::show), its first link given the focus; what
    /// has the focus now gets it back as it closes by the keys or a choice.
    pub fn open(ctx: &Context) {
        ctx.add_plugin(LearnKeys);
        let restore = ctx.memory(|m| m.focused());
        put(
            ctx,
            Some(Open {
                first: true,
                restore,
                drawn: ctx.cumulative_pass_nr(),
                keys: Vec::new(),
            }),
        );
        ctx.request_repaint();
    }

    /// Closes it, the focus going back to what had it as it opened.
    pub fn close(ctx: &Context) {
        if let Some(open) = get(ctx) {
            put(ctx, None);
            if let Some(restore) = open.restore {
                ctx.memory_mut(|m| m.request_focus(restore));
            }
        }
    }

    /// Closes it, leaving the focus where it is: for the panel closing because something
    /// else takes the focus, as a dialog an action opened.
    pub fn dismiss(ctx: &Context) {
        put(ctx, None);
    }

    /// Whether it is open.
    pub fn is_open(ctx: &Context) -> bool {
        get(ctx).is_some()
    }

    /// Draws it while it is open, hung under `anchor`, Learn's button, its end edge on the
    /// button's, and does what its keys and a press outside ask. Returns the id of the link
    /// chosen this frame, which closes it.
    pub fn show(&self, ctx: &Context, anchor: Rect) -> Option<String> {
        let mut open = get(ctx)?;
        open.drawn = ctx.cumulative_pass_nr();
        let keys = std::mem::take(&mut open.keys);
        let t = theme(ctx);
        let at = pos2(
            anchor.right() - t.sizes.learn_panel,
            anchor.bottom() + t.spacing.xxs,
        );
        let shown = Area::new(open_id().with("area"))
            .order(Order::Foreground)
            .fixed_pos(at)
            .constrain(true)
            .role(Role::Dialog)
            .accessible_name(self.name.clone())
            .show(ctx, |ui| self.panel(ui, &t));
        let panel = shown.response.rect;
        let drawn = shown.inner;
        if std::mem::take(&mut open.first)
            && let Some(first) = drawn.stops.first()
        {
            ctx.memory_mut(|m| m.request_focus(first.widget));
        }
        let mut chosen = drawn.chosen;
        let mut close = false;
        let focused = ctx.memory(|m| m.focused());
        let mut at = drawn.stops.iter().position(|s| Some(s.widget) == focused);
        for (key, modifiers) in keys {
            match key {
                Key::Escape => close = true,
                Key::Enter | Key::Space => {
                    chosen = at.map(|at| drawn.stops[at].link.clone()).or(chosen);
                }
                _ => {
                    let parts: Vec<Part> = drawn.stops.iter().map(|s| s.part).collect();
                    at = step(&parts, at, key, modifiers.shift).or(at);
                    if let Some(to) = at {
                        ctx.memory_mut(|m| m.request_focus(drawn.stops[to].widget));
                    }
                }
            }
        }
        // A press outside closes it, the press going on to what is under it; one on Learn
        // is the app's, which closes it.
        let outside = ctx.input(|i| {
            i.pointer.any_pressed()
                && (i.pointer.interact_pos())
                    .is_some_and(|p| !panel.contains(p) && !anchor.contains(p))
        });
        if outside {
            put(ctx, None);
            return None;
        }
        put(ctx, Some(open));
        if chosen.is_some() || close {
            Learn::close(ctx);
        }
        chosen
    }

    /// Draws the panel in place, as the gallery shows it, without its keys; the id of a link
    /// clicked.
    pub fn show_inside(&self, ui: &mut Ui) -> Option<String> {
        let t = theme(ui.ctx());
        self.panel(ui, &t).chosen
    }

    /// The panel's frame and what it holds.
    fn panel(&self, ui: &mut Ui, t: &Theme) -> Drawn {
        let mut drawn = Drawn::default();
        let edge = t.spacing.s + t.shape.popup_hairline;
        Frame::menu(ui.style())
            .corner_radius(t.shape.menu_radius)
            .inner_margin(t.spacing.s)
            .show(ui, |ui| {
                ui.spacing_mut().item_spacing = Vec2::ZERO;
                // Its own width, or as the gallery shows it, the page's where that is less.
                let width = (t.sizes.learn_panel - 2.0 * edge).min(ui.available_width());
                ui.set_width(width);
                let gap = 2.0 * t.spacing.m + t.shape.popup_hairline;
                let column = (width - gap) / 2.0;
                let top = ui.cursor().min;
                let mut height: f32 = 0.0;
                for (at, groups, part) in [
                    (0.0, &self.left, Part::Left),
                    (column + gap, &self.right, Part::Right),
                ] {
                    let rect = Rect::from_min_size(top + vec2(at, 0.0), vec2(column, f32::MAX));
                    let builder = UiBuilder::new()
                        .max_rect(rect)
                        .layout(Layout::top_down(Align::Min));
                    let mut inside = ui.new_child(builder);
                    inside.spacing_mut().item_spacing = Vec2::ZERO;
                    for (index, group) in groups.iter().enumerate() {
                        if index > 0 {
                            inside.add_space(t.spacing.s);
                        }
                        heading(&mut inside, t, &group.title);
                        for link in &group.links {
                            line(&mut inside, t, link, part, &mut drawn);
                        }
                        tiles(&mut inside, t, &group.tiles, &mut drawn);
                    }
                    height = height.max(inside.min_rect().height());
                }
                let columns = Rect::from_min_size(top, vec2(width, height));
                ui.advance_cursor_after_rect(columns);
                let stroke = Stroke::new(t.shape.popup_hairline, t.colors.menu_edge);
                let middle = top.x + column + gap / 2.0;
                ui.painter().vline(middle, columns.y_range(), stroke);
                ui.add_space(t.spacing.s);
                let (_, rule) = ui.allocate_space(vec2(width, t.shape.popup_hairline));
                ui.painter().hline(rule.x_range(), rule.center().y, stroke);
                ui.add_space(t.spacing.xs);
                self.footer_row(ui, t, width, &mut drawn);
            });
        drawn
    }

    /// The footer: its links from the start, its note at the end.
    fn footer_row(&self, ui: &mut Ui, t: &Theme, width: f32, drawn: &mut Drawn) {
        let (_, row) = ui.allocate_space(vec2(width, t.sizes.menu_line));
        let note = ui.painter().layout_no_wrap(
            self.note.clone(),
            FontId::proportional(t.text.small),
            t.colors.text_secondary,
        );
        let icon = Icon::ShowInFolder.size().min(t.text.small);
        let note_width = icon + t.spacing.xs + note.size().x + t.spacing.m;
        let mut x = row.left();
        for link in &self.footer {
            let words = link_words(ui, t, link, f32::INFINITY);
            let wide = t.spacing.m + t.sizes.icon_large + t.spacing.m + words + t.spacing.m;
            let wide = wide.min((row.right() - note_width - x).max(0.0));
            let rect = Rect::from_min_size(pos2(x, row.top()), vec2(wide, row.height()));
            let mut inside = ui.new_child(UiBuilder::new().max_rect(rect));
            line(&mut inside, t, link, Part::Footer, drawn);
            x += wide;
        }
        let end = row.right() - t.spacing.m;
        let text_at = pos2(end - note.size().x, row.center().y - note.size().y / 2.0);
        let icon_rect = Rect::from_center_size(
            pos2(text_at.x - t.spacing.xs - icon / 2.0, row.center().y),
            vec2(icon, icon),
        );
        let painter = ui.painter();
        Icon::ShowInFolder.paint(painter, icon_rect, t.colors.text_secondary);
        let place = Rect::from_min_size(text_at, note.size());
        painter.galley(text_at, note, t.colors.text_secondary);
        let id = open_id().with("note");
        ui.interact(place, id, Sense::hover())
            .widget_info(|| WidgetInfo::labeled(Role::Label, true, &self.note));
    }
}

/// A group's title, in the group labels' capitals, a step quieter than the links.
fn heading(ui: &mut Ui, t: &Theme, title: &str) {
    let font = FontId::proportional(t.text.caption);
    let row = ui.fonts_mut(|f| f.row_height(&font));
    let width = ui.available_width();
    let (id, rect) = ui.allocate_space(vec2(width, t.spacing.s + row + t.spacing.xs));
    let job = group_label_text(t, title, width - 2.0 * t.spacing.m, t.colors.text_secondary);
    let galley = ui.painter().layout_job(job);
    let at = pos2(rect.left() + t.spacing.m, rect.top() + t.spacing.s);
    ui.painter().galley(at, galley, t.colors.text_secondary);
    ui.interact(rect, id, Sense::hover())
        .widget_info(|| WidgetInfo::labeled(Role::Heading, true, title));
}

/// The font of a link's words: the body's, Medium for a strong one.
fn link_font(t: &Theme, link: &LearnLink) -> FontId {
    if link.strong {
        FontId::new(t.text.body, FontFamily::Name(fonts::MEDIUM.into()))
    } else {
        FontId::proportional(t.text.body)
    }
}

/// How wide `link`'s words are, at most `most`.
fn link_words(ui: &Ui, t: &Theme, link: &LearnLink, most: f32) -> f32 {
    let galley = ui
        .painter()
        .layout_no_wrap(link.title.clone(), link_font(t, link), t.colors.text);
    galley.size().x.min(most)
}

/// The response for a link at `rect`: a click target where it can be chosen, else a
/// disabled one saying why; read as a link, its second line or its reason its description.
fn interact(ui: &mut Ui, rect: Rect, link: &LearnLink) -> Response {
    let id = open_id().with(("link", &link.id));
    let response = if link.enabled() {
        ui.interact(rect, id, Sense::click())
    } else {
        ui.add_enabled_ui(false, |ui| ui.interact(rect, id, Sense::click()))
            .inner
    };
    let enabled = link.enabled();
    response.widget_info(|| WidgetInfo::labeled(Role::Link, enabled, &link.title));
    let description = link.why.as_ref().or(link.detail.as_ref()).cloned();
    if let Some(description) = description {
        ui.ctx()
            .accesskit_node_builder(response.id, |node| node.set_description(description));
    }
    match &link.why {
        Some(why) => response.disabled_tip(why.clone()),
        None => response,
    }
}

/// Paints a link's ground: the menu's hover under the pointer, and the focus ring after
/// the keys.
fn ground(ui: &Ui, t: &Theme, rect: Rect, response: &Response, lit: bool) {
    if lit {
        ui.painter()
            .rect_filled(rect, t.shape.radius_large, t.colors.menu_hover);
    }
    if response.has_focus() {
        focus_ring_centred(ui.painter(), rect, t);
    }
}

/// The colours of a link's words and icon: dim while disabled, the menu's under the
/// pointer, else the text's with a quieter icon, or a strong one's in the accent.
fn colours(t: &Theme, link: &LearnLink, lit: bool) -> (egui::Color32, egui::Color32) {
    if !link.enabled() {
        (t.colors.text_disabled, t.colors.text_disabled)
    } else if lit {
        (t.colors.text_on_menu_hover, t.colors.text_on_menu_hover)
    } else if link.strong {
        (t.colors.text, t.colors.accent_text)
    } else {
        (t.colors.text, t.colors.text_secondary)
    }
}

/// One link on a line of its own, `part` of the panel: its icon, its words and, under them,
/// its second line.
fn line(ui: &mut Ui, t: &Theme, link: &LearnLink, part: Part, drawn: &mut Drawn) {
    let small = FontId::proportional(t.text.small);
    let second = link
        .detail
        .as_ref()
        .map_or(0.0, |_| ui.fonts_mut(|f| f.row_height(&small)));
    let width = ui.available_width();
    let (_, rect) = ui.allocate_space(vec2(width, t.sizes.menu_line + second));
    let response = interact(ui, rect, link);
    let lit = link.enabled() && response.hovered();
    ground(ui, t, rect, &response, lit);
    let (words, icon) = colours(t, link, lit);
    let words_row = Rect::from_min_size(rect.min, vec2(rect.width(), t.sizes.menu_line));
    let side = t.sizes.icon_large;
    let icon_rect = Rect::from_center_size(
        pos2(rect.left() + t.spacing.m + side / 2.0, words_row.center().y),
        vec2(side, side),
    );
    let painter = ui.painter();
    link.icon.paint(painter, icon_rect, icon);
    let x = icon_rect.right() + t.spacing.m;
    let room = (rect.right() - t.spacing.m - x).max(0.0);
    let galley = painter.layout_job(truncated(&link.title, link_font(t, link), room, words));
    painter.galley(
        pos2(x, words_row.center().y - galley.size().y / 2.0),
        galley,
        words,
    );
    if let Some(detail) = &link.detail {
        let secondary = if lit { words } else { t.colors.text_secondary };
        let job: LayoutJob = truncated(detail, small, room, secondary);
        let galley = painter.layout_job(job);
        painter.galley(
            pos2(x, words_row.bottom() - t.spacing.xxs),
            galley,
            secondary,
        );
    }
    keep(drawn, link, part, &response);
}

/// A group's tiles, [`ACROSS`] a row: each its icon over its word, on a plate.
fn tiles(ui: &mut Ui, t: &Theme, tiles: &[LearnLink], drawn: &mut Drawn) {
    if tiles.is_empty() {
        return;
    }
    let caption = FontId::proportional(t.text.caption);
    let row = ui.fonts_mut(|f| f.row_height(&caption));
    let width = ui.available_width();
    let gap = t.spacing.xs;
    let across = (width - gap * (ACROSS - 1) as f32) / ACROSS as f32;
    let high =
        (t.spacing.s + t.sizes.icon_large + t.spacing.xs + row + t.spacing.s).max(t.sizes.target);
    let rows = tiles.len().div_ceil(ACROSS);
    ui.add_space(gap);
    let (_, grid) = ui.allocate_space(vec2(width, rows as f32 * (high + gap)));
    for (index, link) in tiles.iter().enumerate() {
        let (r, c) = (index / ACROSS, index % ACROSS);
        let rect = Rect::from_min_size(
            grid.min + vec2(c as f32 * (across + gap), r as f32 * (high + gap)),
            vec2(across, high),
        );
        let response = interact(ui, rect, link);
        let lit = link.enabled() && response.hovered();
        let fill = if lit {
            t.colors.menu_hover
        } else {
            t.colors.button
        };
        ui.painter().rect_filled(rect, t.shape.radius_large, fill);
        ground(ui, t, rect, &response, false);
        let (words, icon) = colours(t, link, lit);
        let side = t.sizes.icon_large;
        let content = side + t.spacing.xs + row;
        let top = rect.center().y - content / 2.0;
        let icon_rect =
            Rect::from_min_size(pos2(rect.center().x - side / 2.0, top), vec2(side, side));
        let painter = ui.painter();
        link.icon.paint(painter, icon_rect, icon);
        let room = rect.width() - 2.0 * t.spacing.xs;
        let galley = painter.layout_job(truncated(&link.title, caption.clone(), room, words));
        painter.galley(
            pos2(
                rect.center().x - galley.size().x / 2.0,
                icon_rect.bottom() + t.spacing.xs,
            ),
            galley,
            words,
        );
        keep(drawn, link, Part::Tile(index), &response);
    }
}

/// Keeps `link`, drawn as `response`, among the stops where it can be chosen, and as the one
/// chosen where it was clicked.
fn keep(drawn: &mut Drawn, link: &LearnLink, part: Part, response: &Response) {
    if !link.enabled() {
        return;
    }
    drawn.stops.push(Stop {
        part,
        widget: response.id,
        link: link.id.clone(),
    });
    if response.clicked() {
        drawn.chosen = Some(link.id.clone());
    }
}

/// Where `key` moves the focus from the stop `at` among `parts`, in reading order; none
/// where it stays. With nothing focused, any key goes to the first. ↓ and ↑ walk the links,
/// the tiles a row at a time; ← and → move along a row of tiles or the footer; Tab, with
/// `back` Shift+Tab, goes to the first link of the next column or the footer, round again.
fn step(parts: &[Part], at: Option<usize>, key: Key, back: bool) -> Option<usize> {
    let Some(at) = at else {
        return (!parts.is_empty()).then_some(0);
    };
    let here = parts[at];
    let tile = |want: usize| parts.iter().position(|p| *p == Part::Tile(want));
    let first_tile = parts.iter().position(|p| matches!(p, Part::Tile(_)));
    let last_tile = parts.iter().rposition(|p| matches!(p, Part::Tile(_)));
    match key {
        Key::ArrowDown => match here {
            Part::Tile(i) => tile(i + ACROSS).or_else(|| {
                last_tile
                    .map(|last| last + 1)
                    .filter(|next| *next < parts.len())
            }),
            _ => (at + 1 < parts.len()).then_some(at + 1),
        },
        Key::ArrowUp => match here {
            Part::Tile(i) if i >= ACROSS => tile(i - ACROSS),
            Part::Tile(_) => first_tile.and_then(|first| first.checked_sub(1)),
            _ if at > 0 => match parts[at - 1] {
                // From under the grid, to its last row's first tile.
                Part::Tile(last) => tile(last - last % ACROSS),
                _ => Some(at - 1),
            },
            _ => None,
        },
        Key::ArrowRight | Key::ArrowLeft => {
            let forward = key == Key::ArrowRight;
            match here {
                Part::Tile(i) => {
                    let along = if forward {
                        (i % ACROSS + 1 < ACROSS).then_some(i + 1)
                    } else {
                        (i % ACROSS > 0).then(|| i - 1)
                    };
                    along.and_then(tile)
                }
                Part::Footer => {
                    let next = if forward { at + 1 } else { at.checked_sub(1)? };
                    (parts.get(next) == Some(&Part::Footer)).then_some(next)
                }
                Part::Left | Part::Right => None,
            }
        }
        Key::Tab => {
            let columns = 3;
            let column = here.column();
            (1..columns)
                .map(|n| {
                    if back {
                        (column + columns - n) % columns
                    } else {
                        (column + n) % columns
                    }
                })
                .find_map(|want| parts.iter().position(|p| p.column() == want))
        }
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The panel's stops as the app's links make them: seven on the left, the window, eight
    /// tiles and four concepts on the right, and the footer's one enabled link.
    fn parts() -> Vec<Part> {
        let mut parts = vec![Part::Left; 7];
        parts.push(Part::Right);
        parts.extend((0..8).map(Part::Tile));
        parts.extend([Part::Right; 4]);
        parts.push(Part::Footer);
        parts
    }

    #[test]
    fn the_arrows_walk_the_links_and_the_tiles_as_a_grid() {
        let parts = parts();
        let down = |at| step(&parts, Some(at), Key::ArrowDown, false);
        let up = |at| step(&parts, Some(at), Key::ArrowUp, false);
        let right = |at| step(&parts, Some(at), Key::ArrowRight, false);
        let left = |at| step(&parts, Some(at), Key::ArrowLeft, false);
        assert_eq!(step(&parts, None, Key::ArrowDown, false), Some(0));
        assert_eq!(down(0), Some(1));
        // The left column's end, then the right column's top: the window, then the tiles.
        assert_eq!(down(6), Some(7));
        assert_eq!(down(7), Some(8));
        // A row of tiles down, then the concepts under the grid.
        assert_eq!(down(9), Some(13));
        assert_eq!(down(13), Some(16));
        assert_eq!(up(16), Some(12));
        assert_eq!(up(13), Some(9));
        assert_eq!(up(9), Some(7));
        // Along a row of tiles, never past its ends.
        assert_eq!(right(8), Some(9));
        assert_eq!(right(11), None);
        assert_eq!(left(12), None);
        assert_eq!(left(13), Some(12));
        // Not along a column.
        assert_eq!(right(0), None);
        // The footer, last, and nothing after it.
        assert_eq!(down(19), Some(20));
        assert_eq!(down(20), None);
        assert_eq!(up(0), None);
    }

    #[test]
    fn tab_goes_to_the_next_column_and_the_footer_round_again() {
        let parts = parts();
        let tab = |at, back| step(&parts, Some(at), Key::Tab, back);
        assert_eq!(tab(3, false), Some(7));
        assert_eq!(tab(10, false), Some(20));
        assert_eq!(tab(20, false), Some(0));
        assert_eq!(tab(0, true), Some(20));
        assert_eq!(tab(20, true), Some(7));
    }
}
