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

//! The components every screen is built from (`docs/gui.md`, Components).
//!
//! Each is a builder: given its value, `show` draws it and reports what the user did,
//! and the app turns that into a session command. A component holds no value the engine
//! owns, only transient state such as a drag or a field's draft, in egui's memory. It
//! reads the theme and the language from the context, and reports its role, its full
//! name and its value to AccessKit, so screen readers and the interaction tests find it.
//!
//! Checkboxes, text buttons and icon buttons are the design system's own: [`Checkbox`],
//! [`Button`] and [`ToolButton`] drawn from one plate, [`IconButton`] with none (decision
//! 81), all with one focus ring; the few egui buttons left take the plate through the
//! theme. Menus are the popup
//! service's plain lists, never egui's `Popup`.

mod about;
mod action_row;
mod agx_curve;
mod alert;
mod band_graph;
mod batch_bar;
mod bottom_sheet;
mod browser;
mod browser_edge;
mod button;
mod buttons_row;
mod checkbox;
mod checks;
mod choice;
mod collapsible_group;
mod colour_swatch;
mod colour_wheels;
mod cursor_well;
mod curve;
mod curve_point;
mod equalizer;
mod fact_list;
mod field_well;
mod fields_row;
mod grid_cell;
mod grid_far_side;
mod group;
mod help_button;
mod histogram;
mod hue_curve;
mod icon_button;
mod input_hover;
mod jobs;
mod learn;
mod lens_list;
mod levels_graph;
mod line_row;
mod marker;
mod more_line;
mod notices;
mod photo_frame;
mod picker;
mod plate;
mod rail;
mod readout_row;
mod reference_row;
mod reorder;
mod rocker;
mod section;
mod segmented;
mod setting_rows;
pub mod settings;
mod sheet;
mod show_as;
mod shrink;
mod sigmoid_curve;
mod slider;
mod steps;
mod strip;
mod swatches;
mod switch;
mod tabs;
mod tag;
mod text_field;
mod toggle_row;
mod tonal_ranges;
mod toolbar;
mod tools_panel;
mod track_span;
mod value_field;
mod view_marks;
mod viewer_bar;
mod warning_row;
mod wheel;

pub use about::{About, AboutTag, Tint};
pub use action_row::ActionRow;
pub use agx_curve::{AgxCurve, CurveEnd};
pub use alert::{AlertBody, AlertResponse, ButtonOrder};
pub use batch_bar::{BatchBar, BatchBarOutput};
pub use bottom_sheet::{SheetHandle, SheetHeights, SheetRest};
pub use browser::{
    BarOption, Browser, BrowserAction, BrowserBarAction, BrowserOutput, BrowserPosition, CellMenu,
    Sort, SortKey, SpaceMenu, Thumb, ThumbnailShape, ThumbnailSize, browser_height, browser_lines,
    browser_thickness, browser_width,
};
pub use browser_edge::{BrowserEdge, BrowserEdgeAction};
pub use button::Button;
pub use buttons_row::{ButtonsAction, ButtonsRow};
pub use checkbox::Checkbox;
pub use checks::{CheckGesture, Checks};
pub use choice::{Choice, ChoiceAction, ChoiceBox, ChoiceStyle};
pub use collapsible_group::{CollapsibleGroup, GroupOutput};
pub use colour_swatch::ColourSwatch;
pub use colour_wheels::{ColourWheel, ColourWheels, ColourWheelsAction};
pub use cursor_well::{
    CursorWell, CursorWellAction, WellCursor, WellGroup, WellOption, WellSetting,
};
pub use curve::{Axis, Curve, CurveAction, HistogramInk, percent};
pub use curve_point::CurvePoint;
pub use equalizer::{
    Equalizer, EqualizerAction, EqualizerReading, MaskHistogram, Raise, Settle, ZonesStrip,
};
pub use fact_list::{Fact, FactCut, FactEnd, FactList, FactListOutput, FactMarks, Marks};
pub use field_well::{FieldOutput, FieldWell};
pub use fields_row::{FieldsRow, RowField};
pub use grid_cell::{
    CellAction, CellCheck, CellMark, CellPicture, CellRating, CellStatus, ColourLabel,
    ColourLabels, GridCell, GridCellOutput, RatingNotes, rating_notes, set_rating_notes,
};
pub use grid_far_side::GridFarSide;
pub use group::{PlainGroup, group_label_text};
pub use help_button::HelpButton;
pub use histogram::{
    Channel, Clipped, Histogram, HistogramAction, HistogramBins, Scale, Scope, ScopeView,
    VectorscopeBins, WaveformBins, peak,
};
pub use hue_curve::{HueCurve, HueCurveAction};
pub use icon_button::{IconButton, ToolButton};
pub(crate) use input_hover::InputHover;
pub use jobs::{
    ActivityAction, FileManager, Job, JobArg, JobFailure, JobId, JobMessage, JobPhase, Jobs,
    RowMenu, failure_line, kind_icon,
};
pub use learn::{Learn, LearnGroup, LearnLink};
pub use lens_list::{Candidate, LensList, LensListAction, Lists};
pub use levels_graph::{LevelsAction, LevelsGraph};
pub use line_row::{EndAction, EndItem, LineAction, LineReadout, LineRow, LineStart};
pub use marker::{Marker, marker, set_marker};
pub use more_line::MoreLine;
pub use notices::{NoticeKind, NoticeLanes, NoticeOutput, NoticePlate};
pub use photo_frame::{
    CAPTION_GAP, CAPTION_HEIGHT, CaptionCentre, CaptionFit, CaptionMark, CaptionName,
    CaptionOutput, CaptionTips, Margin, PhotoCaption, PhotoFrame, Placed, middle_cut,
};
pub use picker::{PickerAction, PickerButton, PickerMarks, PickerPlace};
pub use plate::ButtonState;
pub use rail::{Rail, RailLine, RailNode};
pub use readout_row::ReadoutRow;
pub use reference_row::{Reference, ReferenceAction, ReferenceRow};
pub use reorder::reorder;
pub use rocker::{Rocker, RockerForm};
pub use section::{
    HeaderButton, Section, SectionAction, SectionOutput, Slot, section_body, section_list,
};
pub use segmented::Segmented;
pub use setting_rows::{
    Fix, PathChoice, PathRow, PathRowOutput, Problem, TEXT_FIELD_WIDTH, TextFieldRow,
    TextRowOutput, WarningButton,
};
pub use sheet::{
    COLUMN_LEAST, COLUMN_MOST, COLUMN_WIDTH, FOOTER, GridMessage, ImportWindow, Returned,
    SelectButton, Sheet, SheetCell, SheetOutput, Summary, grid_whole,
};
pub use show_as::{SecondView, ShowAs, ShownAs, TwoViewsOpenIn};
pub use sigmoid_curve::SigmoidCurve;
pub(crate) use slider::{Line, paint_line, written};
pub use slider::{
    Mark, Quad, SliderAction, SliderCurve, SliderRow, Track, control_span_id, keep_span, kept_span,
    rest_span, takes_digits, widened_span,
};
pub use swatches::{Swatch, SwatchFill, Swatches};
pub use switch::Switch;
pub use tabs::Tabs;
pub use tag::Tag;
pub use text_field::{PathField, PathOutput, TextField, Variable};
pub use toggle_row::ToggleRow;
pub use tonal_ranges::TonalRanges;
pub use toolbar::{
    CaptionStyle, Customising, EditMenu, HitAreas, MenuButtonStyle, SaveState, Toolbar,
    ToolbarAction, ToolbarButton, ToolbarEdit, ToolbarEntry, ToolbarMenu, ToolbarSpot,
    UpdateButton, UpdateTip, caption_button,
};
pub use tools_panel::{
    FindBar, FindBarAction, PanelBody, PanelEdge, PanelEdgeAction, PanelTab, TabBar, TabBarAction,
    TabMenu, ToolsPanelPosition, quiet_scroll, quiet_scroll_bare, quiet_scroll_rows, space_below,
};
pub(crate) use value_field::takes;
pub use value_field::{Chevron, ValueField};
pub use view_marks::ViewMarks;
pub use viewer_bar::{
    Overlays, Toggle, ViewerBar, ViewerBarAction, Zoom, percent_label, zoom_label,
};
pub use warning_row::WarningRow;
pub use wheel::{Wheel, in_notches, key_scale, set_wheel_scrolls_panel, wheel_scrolls_panel};

use egui::accesskit::HasPopup;
use egui::text::LayoutJob;
use egui::{
    Align, Color32, FocusDirection, FontId, Key, Modifiers, Painter, Pos2, Rect, Response, Stroke,
    StrokeKind,
};

use crate::Theme;
use crate::popup::{self, Answer, Entry, Request};
use crate::touch::{self, Secondary};

/// A pull-down menu hung from `button`, the popup service's (decision 40): the button, or ↓
/// while it has the focus, opens it, and a second press closes it. `entries` is built only
/// as it opens. The button says to screen readers that it has a menu and whether it is
/// open, as the menu button does. Returns the id of the item chosen this frame; the focus
/// goes back to the button as the service gives it. Drawn, and answered, in the frame it
/// opens in.
pub fn pull_down(
    ui: &egui::Ui,
    button: &Response,
    name: &str,
    entries: impl FnOnce() -> Vec<Entry>,
) -> Option<String> {
    let ctx = ui.ctx();
    let id = popup::button_menu(button.id);
    let open = popup::is_open(ctx, id);
    let down = !open
        && button.has_focus()
        && ui
            .input_mut(|i| i.modifiers.is_none() && i.consume_key(Modifiers::NONE, Key::ArrowDown));
    if down {
        // egui's focus would move down too.
        ui.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
    if button.clicked() || down {
        if open {
            popup::close(ctx, id);
        } else {
            let request = Request::pull_down(button.rect, name, entries()).opened_by(button.id);
            popup::open(ctx, id, request);
        }
    }
    let open = popup::is_open(ctx, id);
    if open {
        popup::show(ctx);
    }
    ctx.accesskit_node_builder(button.id, |node| {
        node.set_has_popup(HasPopup::Menu);
        node.set_expanded(open);
    });
    match popup::answer(ctx, id) {
        Some(Answer::Chosen(chosen)) => Some(chosen),
        _ => None,
    }
}

/// The menu of the control `response` belongs to, a pull-down of the popup service's
/// opening at the pointer as the control is right-clicked or long-pressed, or under it as
/// the keyboard's menu key or Shift+F10 is pressed while it has the focus (`docs/gui.md`,
/// Popups). `name` is what screen readers call it, `entries` built only as it opens.
/// Returns the id of the item chosen this frame.
pub fn context_menu(
    ui: &egui::Ui,
    response: &Response,
    name: &str,
    entries: impl FnOnce() -> Vec<Entry>,
) -> Option<String> {
    let keys = response.has_focus()
        && ui.input_mut(|i| {
            i.consume_key(Modifiers::NONE, Key::Menu) || i.consume_key(Modifiers::SHIFT, Key::F10)
        });
    let asked = touch::secondary_clicked(response, Secondary::Menu) || keys;
    menu_of(ui, response, name, (asked, keys), entries)
}

/// [`context_menu`]'s pull-down, opened where `asked` says so: under the control where
/// `under`, as the keys open it, else at the pointer. For a control that opens its menu on
/// more than a right-click, as an item whose click offers one command, or whose keys come
/// from [`menu_asked`]. Returns the id of the item chosen this frame.
pub fn menu_of(
    ui: &egui::Ui,
    response: &Response,
    name: &str,
    (asked, under): (bool, bool),
    entries: impl FnOnce() -> Vec<Entry>,
) -> Option<String> {
    let ctx = ui.ctx();
    let id = response.id.with("context menu");
    if asked {
        let at = if under {
            response.rect.left_bottom()
        } else {
            response
                .interact_pointer_pos()
                .unwrap_or(response.rect.left_bottom())
        };
        let anchor = Rect::from_min_size(at, egui::Vec2::ZERO);
        let request = Request::pull_down(anchor, name, entries()).opened_by(response.id);
        popup::open(ctx, id, request);
    }
    if popup::is_open(ctx, id) {
        popup::show(ctx);
    }
    match popup::answer(ctx, id) {
        Some(Answer::Chosen(chosen)) => Some(chosen),
        _ => None,
    }
}

/// Whether `response` was right-clicked this frame, or long-pressed with a finger
/// ([`touch::secondary_clicked`], decision 94), or on the Mac clicked with Control held,
/// which asks for its menu as a right-click does (decision 91): that click is then
/// no click, so its caller takes no primary action for it. Control is read from the
/// button's coming up over `response`, which a release of Control later in the same frame
/// does not undo.
pub fn context_click(ctx: &egui::Context, response: &Response) -> bool {
    let mac = ctx.os() == egui::os::OperatingSystem::Mac;
    let control = || {
        ctx.input(|i| {
            i.events.iter().any(|event| {
                matches!(event, egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed: false,
                    modifiers,
                } if modifiers.ctrl && response.interact_rect.contains(*pos))
            })
        })
    };
    touch::secondary_clicked(response, Secondary::Menu) || (mac && response.clicked() && control())
}

/// `text` in a polite live region `id` at `at`, a status that takes no room: screen
/// readers say it as it comes and as it changes, never moving the focus. Empty while there
/// is nothing to say.
pub fn announce(ui: &egui::Ui, id: egui::Id, at: Pos2, text: &str) {
    live_status(ui, id, at, text, egui::accesskit::Live::Polite);
}

/// [`announce`] with how it is said: `live`, as a problem's words are assertively.
fn live_status(ui: &egui::Ui, id: egui::Id, at: Pos2, text: &str, live: egui::accesskit::Live) {
    let status = ui.interact(
        Rect::from_min_size(at, egui::Vec2::ZERO),
        id,
        egui::Sense::hover(),
    );
    status.widget_info(|| egui::WidgetInfo::labeled(egui::accesskit::Role::Status, true, text));
    (ui.ctx()).accesskit_node_builder(status.id, |node| node.set_live(live));
}

/// Whether `response`'s element asked for its menu this frame other than by the pointer
/// (decision 91): AccessKit's ShowContextMenu for it, or the menu key or Shift+F10 while it
/// has the focus, each taken out of the frame's input. It tells screen readers the element
/// has a menu, so they offer ShowContextMenu for it.
pub fn menu_asked(ctx: &egui::Context, response: &Response) -> bool {
    menu_asked_of(ctx, response.id, response.has_focus())
}

/// [`menu_asked`] for the element `id`, `focused` saying whether it has the focus, where
/// its response is not at hand, as a focused face of the cursors' well is the Toolbar's.
pub(crate) fn menu_asked_of(ctx: &egui::Context, id: egui::Id, focused: bool) -> bool {
    ctx.accesskit_node_builder(id, |node| {
        node.add_action(egui::accesskit::Action::ShowContextMenu);
    });
    ctx.input_mut(|i| {
        let mut asked = false;
        i.consume_accesskit_action_requests(id, |request| {
            let show = request.action == egui::accesskit::Action::ShowContextMenu;
            asked |= show;
            show
        });
        let keys = |i: &mut egui::InputState| {
            i.consume_key(Modifiers::NONE, Key::Menu) || i.consume_key(Modifiers::SHIFT, Key::F10)
        };
        asked || (focused && keys(i))
    })
}

/// Whether the frame asked to copy, Ctrl+C (Cmd+C), the copy taken out of the frame so
/// nothing else acts on it: for a focused read-only control, which copies its own value.
pub fn copy_asked(ui: &egui::Ui) -> bool {
    ui.input_mut(|i| {
        let asked = i.events.iter().any(|e| matches!(e, egui::Event::Copy));
        i.events.retain(|e| !matches!(e, egui::Event::Copy));
        asked
    })
}

/// Keeps the keys `filter` names, its arrows among them, with the focused widget `id`,
/// never egui's to move the focus with, from the frame it is called in. egui reads a
/// frame's arrows for its own move as the frame starts, with the filter the last frame
/// left, so in the frame right after F6, Tab or a click gave `id` the focus it has none
/// yet: a plain arrow `filter` keeps would move the focus on at that frame's end, though
/// the widget took the arrow. That move is cancelled; a Tab is left to move it.
pub fn keep_keys(ctx: &egui::Context, id: egui::Id, filter: egui::EventFilter) {
    ctx.memory_mut(|m| m.set_focus_lock_filter(id, filter));
    let arrow = ctx.input(|i| {
        i.raw.events.iter().any(|event| {
            matches!(
                event,
                egui::Event::Key {
                    key: Key::ArrowLeft | Key::ArrowRight | Key::ArrowUp | Key::ArrowDown,
                    pressed: true,
                    modifiers,
                    ..
                } if !modifiers.any()
            ) && filter.matches(event)
        })
    });
    if arrow && ctx.memory(|m| m.has_focus(id)) {
        ctx.memory_mut(|m| m.move_focus(FocusDirection::None));
    }
}

/// Whether `event` is a press of Tab that moves the focus, and which way: forward for a
/// plain Tab, back for Shift+Tab; none for any other event, Tab with Alt or Ctrl among
/// them, Cmd on the Mac, where Ctrl+Shift+Tab goes back as Shift+Tab does, as egui's own
/// move does.
pub fn focus_tab(event: &egui::Event) -> Option<bool> {
    match event {
        egui::Event::Key {
            key: Key::Tab,
            pressed: true,
            modifiers,
            ..
        } if modifiers.is_none() || modifiers.shift_only() => Some(!modifiers.shift),
        _ => None,
    }
}

/// Where Tab, or Shift+Tab where not `forward`, takes the focus to keep it among `stops`,
/// a modal part's in the order the last pass met them, from `focused`: past the last to
/// the first and back, and from anywhere outside them to the first, or the last going
/// back; none where egui's own move stays among them.
pub fn wrapped_tab(
    stops: &[egui::Id],
    focused: Option<egui::Id>,
    forward: bool,
) -> Option<egui::Id> {
    let (first, last) = (stops.first()?, stops.last()?);
    let at = focused.and_then(|id| stops.iter().position(|stop| *stop == id));
    match (at, forward) {
        (None, true) => Some(*first),
        (None, false) => Some(*last),
        (Some(at), true) if at + 1 == stops.len() => Some(*first),
        (Some(0), false) => Some(*last),
        _ => None,
    }
}

/// `text` on one line at most `width` wide, cut at its end with … when longer.
pub fn truncated(text: &str, font: FontId, width: f32, colour: Color32) -> LayoutJob {
    let mut job = LayoutJob::simple_singleline(text.to_owned(), font, colour);
    job.wrap.max_width = width;
    job.wrap.max_rows = 1;
    job.wrap.break_anywhere = true;
    job.halign = Align::LEFT;
    job
}

/// How far text sits from the ends of a value field or a dropdown's box: the wireframe's 4
/// points of padding inside its 1-point border, as the browser draws it; also where a
/// slider's value at rest and a Blended option end.
pub fn field_inset(t: &Theme) -> f32 {
    t.spacing.xs + t.shape.hairline
}

/// How a field is drawn where it is not a tool's, a field high in the small text on
/// `sunken`: a Settings control's ([`settings`]), a box high in the body text, framed.
/// What it takes, and how, stays the field's own.
#[derive(Clone, Debug)]
pub(crate) struct FieldLook {
    pub height: f32,
    pub font: FontId,
    /// Its text while enabled.
    pub colour: Color32,
    /// Its well, none where the caller draws one round it.
    pub fill: Option<Color32>,
    /// A hairline round the well, in this colour.
    pub frame: Option<Color32>,
    /// Room at the text's start besides the field's inset, for an icon the caller draws
    /// there, as a search field's magnifier.
    pub lead: f32,
}

/// Tells screen readers the keys that run a control, as its tooltip spells them.
fn report_shortcut(ui: &egui::Ui, id: egui::Id, keys: &str) {
    ui.ctx()
        .accesskit_node_builder(id, |node| node.set_keyboard_shortcut(keys));
}

/// Whether focus rings show: after a key or a screen reader's request, not after a click
/// or a drag, as browsers' `:focus-visible` does. A slider being dragged has focus, and a
/// ring around it then says nothing the hand doesn't already know.
#[derive(Debug)]
pub(crate) struct FocusVisible {
    keyboard: bool,
}

impl Default for FocusVisible {
    // Before any input, focus given by the app shows.
    fn default() -> Self {
        Self { keyboard: true }
    }
}

impl egui::plugin::Plugin for FocusVisible {
    fn debug_name(&self) -> &'static str {
        "apertrust focus rings"
    }

    fn input_hook(&mut self, _ctx: &egui::Context, input: &mut egui::RawInput) {
        for event in &input.events {
            match event {
                egui::Event::Key { pressed: true, .. } | egui::Event::AccessKitActionRequest(_) => {
                    self.keyboard = true;
                }
                egui::Event::PointerButton { pressed: true, .. } | egui::Event::Touch { .. } => {
                    self.keyboard = false;
                }
                _ => {}
            }
        }
    }
}

/// The kept marker beside a row's label, as slider and choice rows draw it: ● while
/// `kept`, ○ while `hinted`, under the pointer or focus on a row that takes input, and
/// nothing otherwise. `fade` dims ● on a disabled row.
fn paint_keep_marker(
    painter: &Painter,
    centre: Pos2,
    kept: bool,
    hinted: bool,
    t: &Theme,
    fade: impl Fn(Color32) -> Color32,
) {
    if kept {
        painter.circle_filled(centre, 4.0, fade(t.colors.kept_marker));
    } else if hinted {
        painter.circle_stroke(centre, 3.6, Stroke::new(1.2, t.colors.text_secondary));
    }
}

/// The colour of an icon in a button: `text_secondary` at rest, a step quieter than the
/// words beside it, and `text` while `lit` (`docs/gui.md`, Quieter icons, lighter headings,
/// 2-point borders). An icon that shows a state that is on, or that is data, is not drawn
/// with this.
fn icon_colour(t: &Theme, enabled: bool, lit: bool) -> Color32 {
    if !enabled {
        t.colors.text_disabled
    } else if lit {
        t.colors.text
    } else {
        t.colors.text_secondary
    }
}

/// Whether the control `response` belongs to lights its icon: under the pointer, pressed,
/// or focused while focus rings show (keyboard focus, not a click's).
fn icon_lit(ctx: &egui::Context, response: &Response) -> bool {
    response.hovered()
        || response.is_pointer_button_down_on()
        || (response.has_focus() && focus_shows(ctx))
}

/// Whether focus rings show now ([`FocusVisible`]).
pub(crate) fn focus_shows(ctx: &egui::Context) -> bool {
    ctx.with_plugin(|focus: &mut FocusVisible| focus.keyboard)
        .unwrap_or(true)
}

/// Whether `rect` is under the pointer as a hover state reads it: the pointer over it, in
/// `ui`'s layer and clip, while no other control is being dragged ([`dragging_other`]).
/// `id` is the control's own, which keeps its hover while it is the one dragged; `None`
/// where no drag starts. A widget whose hover a rectangle, or a place inside it, decides
/// asks this, never the pointer's position alone (`Ui::rect_contains_pointer`, the hover
/// position), which lights whatever a drag passes over; egui's `Response::hovered`
/// already reads a drag so.
pub fn under_pointer(ui: &egui::Ui, rect: Rect, id: Option<egui::Id>) -> bool {
    ui.rect_contains_pointer(rect) && !dragging_other(ui.ctx(), id)
}

/// Whether a control other than `id` is being dragged, under which nothing else shows its
/// hover state ([`under_pointer`]): for a hover read from a response's `contains_pointer`.
pub fn dragging_other(ctx: &egui::Context, id: Option<egui::Id>) -> bool {
    ctx.dragged_id().is_some_and(|dragged| Some(dragged) != id)
}

/// The ring around a focused control, while focus rings show.
fn focus_ring(painter: &Painter, rect: Rect, t: &Theme) {
    ring(painter, rect, t, StrokeKind::Outside);
}

/// The ring centred on `rect`'s edge, while focus rings show: around a whole row, whose
/// neighbours an outside ring would run into, as a list's line in the app is.
pub fn focus_ring_centred(painter: &Painter, rect: Rect, t: &Theme) {
    ring(painter, rect, t, StrokeKind::Middle);
}

/// The ring round a focused round control, a circle of `radius` at `centre`, while focus
/// rings show.
fn focus_ring_round(painter: &Painter, centre: Pos2, radius: f32, t: &Theme) {
    if focus_shows(painter.ctx()) {
        let width = t.shape.focus_width;
        let stroke = Stroke::new(width, t.colors.focus_ring);
        painter.circle_stroke(centre, radius + width / 2.0, stroke);
    }
}

fn ring(painter: &Painter, rect: Rect, t: &Theme, kind: StrokeKind) {
    if !focus_shows(painter.ctx()) {
        return;
    }
    painter.rect_stroke(
        rect,
        t.shape.radius,
        Stroke::new(t.shape.focus_width, t.colors.focus_ring),
        kind,
    );
}

#[cfg(test)]
mod tests {
    use egui::plugin::Plugin;
    use egui::{Event, Key, Modifiers, PointerButton, RawInput, pos2};

    use super::FocusVisible;

    fn after(focus: &mut FocusVisible, event: Event) -> bool {
        let mut input = RawInput {
            events: vec![event],
            ..RawInput::default()
        };
        focus.input_hook(&egui::Context::default(), &mut input);
        focus.keyboard
    }

    #[test]
    fn rings_show_after_a_key_and_hide_after_a_click() {
        let mut focus = FocusVisible::default();
        assert!(focus.keyboard);
        let click = Event::PointerButton {
            pos: pos2(0.0, 0.0),
            button: PointerButton::Primary,
            pressed: true,
            modifiers: Modifiers::NONE,
        };
        assert!(!after(&mut focus, click));
        let tab = Event::Key {
            key: Key::Tab,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        };
        assert!(after(&mut focus, tab));
        // Moving the pointer alone changes nothing.
        assert!(after(&mut focus, Event::PointerMoved(pos2(5.0, 5.0))));
    }
}
