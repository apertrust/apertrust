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

//! A section of the Tools panel: a tool, one that edits the photo or a utility such as
//! Scopes or History, which edits nothing.
//!
//! The header holds its slot, or the chevron, and the title, then the buttons, in the
//! wireframe's order:
//! an editing tool's reset, presets and options, a utility's options alone, or with a reset
//! before them where it has one, as History's resets the edit, each as narrow as its
//! icon and evenly spaced, the last one's ink ending where the rows do. An editing tool's
//! options are drawn disabled while it gives them nothing to hold; a utility with
//! presets of its own, the Export tool, has the presets button between its reset and its
//! options ([`Section::utility_presets`]). A title that would
//! run under the buttons is cut at its end with …, whole in the tooltip and for screen
//! readers. A closed section is its header alone, with no summary of what is set. An open
//! section shows what is above its tabs ([`Section::above_tabs`]), its tabs, if it has any,
//! and its body. Holding H over a section, or with its
//! header in focus, shows the photo without it: the section reports that it is peeking, and
//! the app asks the engine. The section never reads the key itself: the app's actions
//! registry says whether it is held ([`Section::peek`]), so the key can be rebound.
//!
//! A section given what it is for ([`Section::about`]) shows it in its header's tooltip,
//! over the chevron, the title and the empty space, after the tooltips' delay at rest or
//! with the header focused by a key, beside the Tools panel (`docs/gui.md`, The header's
//! tooltip); screen readers hear the same words as the header's description.
//!
//! A section given a slot ([`Section::slot`]; decision 115) starts its header with it in
//! place of the chevron, `sizes.section_slot` wide, every title after it at one edge: a
//! processing tool's [`Rocker`], a target of its own, never opening or closing the section,
//! or a utility's 16-point icon in `text_secondary`, no button, a click on it the header's,
//! as a click on a fixed rocker, or one that is no button, is. The rest of the header, but
//! its buttons, opens and closes the section, with no tint under the pointer. A section
//! given none keeps the chevron.
//!
//! Tab and screen readers go through the header in the order it is drawn: its rocker where
//! it is a button, its title, then its buttons left to right.

use egui::{
    Align, FontFamily, FontId, Layout, Margin, Rect, Role, Sense, Stroke, Ui, UiBuilder,
    WidgetInfo, pos2, vec2,
};

use super::about::{self, About, Asked};
use super::{
    IconButton, Rocker, SecondView, ShowAs, ShownAs, Tabs, focus_ring, focus_shows, icon_colour,
    icon_lit, pull_down, truncated,
};
use crate::Tip as _;
use crate::i18n::Args;
use crate::icons::STROKE;
use crate::popup::Entry;
use crate::touch::{self, Rank};
use crate::{Icon, Mode, fonts, theme, translator};

/// What the user did to a section's frame this frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SectionAction {
    /// Open it, or close it.
    Toggle,
    /// A click, or Space, on its rocker ([`Slot::Rocker`]): turn the tool on or off, the
    /// caller's command to send. Never with [`SectionAction::Toggle`] for the same click.
    Rocker,
    /// A click on its wand ([`Section::auto_adjust`]): run the tool's auto adjust, the
    /// caller's command to send (decision 143).
    AutoAdjust,
    /// A click on the button at this index of [`Section::buttons`].
    Button(usize),
    Reset,
    Presets,
    Options,
    /// Another of the section's tabs.
    Tab(usize),
    /// Alt+↑ or Alt+↓ (Option on a Mac) on its focused header, where it can move
    /// ([`Section::movable`]): one place up or down in its list, the app's to carry out.
    MoveUp,
    MoveDown,
    /// A click on the link of the header's tooltip ([`Section::about`]): open the tool's
    /// page in the Guide, as Help does, the app's to carry out.
    Guide,
}

/// What the section reports: the user's actions, and whether the photo should show
/// without it while H is held.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SectionOutput {
    pub actions: Vec<SectionAction>,
    pub peeking: bool,
    /// The id of the item chosen this frame in the menu its options button opens, given
    /// by [`Section::options_menu`].
    pub chosen: Option<String>,
    /// The options button where it opens a menu or is a utility's, by which its menu's
    /// popup is known (`popup::button_menu`), so its caller can close it.
    pub options: Option<egui::Id>,
    /// The id of the item chosen this frame in the menu the presets button opens, given by
    /// [`Section::presets_menu`].
    pub preset: Option<String>,
    /// The presets button where it opens a menu, by which its menu's popup is known, as
    /// [`SectionOutput::options`].
    pub presets: Option<egui::Id>,
    /// The id of the row chosen this frame in the menu ＋ opens, given by
    /// [`Section::rows_menu`]: a row to show or hide.
    pub rows: Option<String>,
    /// The header's toggle, its chevron and title, by which its caller gives screen readers
    /// what else it can do to the section (AccessKit's custom actions).
    pub header: Option<egui::Id>,
    /// The view the user chose with the Show as switch this frame ([`Section::show_as`]).
    pub show_as: Option<ShownAs>,
    /// Whether the header has the focus.
    pub focused: bool,
    /// Its rocker where it is a button, by which its caller gives screen readers its
    /// description; none for a fixed one, one that is no button, or another slot.
    pub rocker: Option<egui::Id>,
}

/// An icon button a tool declares for its header, before its reset ([`Section::buttons`]).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HeaderButton {
    pub icon: Icon,
    /// Its accessible name, translated, and its tooltip unless `tip` says more.
    pub name: String,
    /// Its tooltip, translated, in place of its name: why it is drawn disabled.
    pub tip: Option<String>,
    pub enabled: bool,
}

/// What a section header's slot holds, at its start in place of the chevron (decision 115).
pub enum Slot<'a> {
    /// A processing tool's rocker, its own target.
    Rocker(Rocker<'a>),
    /// A utility's own icon: decoration, no button, a click on it the header's.
    Icon(Icon),
}

pub struct Section<'a> {
    title: &'a str,
    open: bool,
    tabs: &'a [&'a str],
    tab: usize,
    /// Tabs that cannot be chosen yet, by index, and their tooltip.
    disabled_tabs: (&'a [usize], &'a str),
    marked_tabs: &'a [usize],
    tab_tips: &'a [&'a str],
    /// The Show as switch at the tab strip's end: the view shown, and whether the tab
    /// has a second one.
    show_as: Option<(ShownAs, bool)>,
    /// The tool's second view, which the switch's second button shows.
    second_view: SecondView,
    edits: bool,
    /// An editing tool's wand before its reset, its tooltip and whether it can run
    /// ([`Self::auto_adjust`]).
    auto_adjust: Option<(String, bool)>,
    /// The buttons a tool declares, drawn before the reset ([`Self::buttons`]).
    buttons: Vec<HeaderButton>,
    reset: bool,
    /// A utility's reset button, by its name, where it has one.
    utility_reset: Option<&'a str>,
    /// A utility's presets button, by its name, where it has one.
    utility_presets: Option<&'a str>,
    /// Why a utility's presets button is drawn disabled, its tooltip.
    presets_later: Option<&'a str>,
    /// A utility's ＋, Rows Shown, by its name, where it has one.
    rows_shown: Option<&'a str>,
    /// What ＋ opens: the groups, each a submenu of its rows checked where shown.
    rows_menu: Option<Vec<Entry>>,
    presets: bool,
    options: bool,
    /// What the options button opens, a pull-down of the popup service's, where the
    /// section gives one.
    menu: Option<Vec<Entry>>,
    /// What the presets button opens, built only as it opens, where the section gives
    /// one.
    presets_menu: Option<Entries<'a>>,
    peek: bool,
    not_applied: bool,
    /// What its header's tooltip says, where the section has it.
    about: Option<About>,
    /// Whether Alt+↑ and Alt+↓ on its focused header move it.
    movable: bool,
    /// Where a tool Find Tool… found lives, and whether it is hidden ([`Self::found`]).
    found: Option<(String, bool)>,
    /// What starts its header, in place of the chevron ([`Self::slot`]).
    slot: Option<Slot<'a>>,
    /// What it draws above its tabs while open ([`Self::above_tabs`]).
    above_tabs: Option<Body<'a>>,
}

impl Section<'_> {
    /// The body's margin at its start and end, 12 points (`spacing.l`): a tool's rows
    /// start inside it, and a [`section_list`]'s scroll bar floats in its end.
    pub fn body_margin(t: &crate::Theme) -> f32 {
        t.spacing.l
    }
}

/// What a section draws inside it while open.
type Body<'b> = Box<dyn FnOnce(&mut Ui) + 'b>;

/// A menu's entries, built only as it opens.
type Entries<'b> = Box<dyn FnOnce() -> Vec<Entry> + 'b>;

impl<'a> Section<'a> {
    /// A utility section: options only. `title` is translated.
    pub fn new(title: &'a str, open: bool) -> Self {
        Section {
            title,
            open,
            tabs: &[],
            tab: 0,
            disabled_tabs: (&[], ""),
            marked_tabs: &[],
            tab_tips: &[],
            show_as: None,
            second_view: SecondView::Graph,
            edits: false,
            auto_adjust: None,
            buttons: Vec::new(),
            reset: true,
            utility_reset: None,
            utility_presets: None,
            presets_later: None,
            rows_shown: None,
            rows_menu: None,
            presets: true,
            options: true,
            menu: None,
            presets_menu: None,
            peek: false,
            not_applied: false,
            about: None,
            movable: false,
            found: None,
            slot: None,
            above_tabs: None,
        }
    }

    /// What starts the header in place of the chevron (decision 115): a processing tool's
    /// rocker, whose click comes back as [`SectionAction::Rocker`] and never opens or closes
    /// the section, or a utility's icon.
    pub fn slot(mut self, slot: Slot<'a>) -> Self {
        self.slot = Some(slot);
        self
    }

    /// Whether the section can move in its list, as one in a tab of the Tools panel can
    /// (decision 83): Alt+↑ and Alt+↓ (Option on a Mac) on its focused header are then its
    /// own keys, reported as [`SectionAction::MoveUp`] and [`SectionAction::MoveDown`],
    /// repeating while held. Where it is at an end, the app does nothing.
    pub fn movable(mut self, movable: bool) -> Self {
        self.movable = movable;
        self
    }

    /// A tool that edits the photo: reset, presets and options, its options drawn disabled
    /// ("No options yet", `section-options-none`) unless it gives them a menu
    /// ([`Self::options_menu`]).
    pub fn edits(mut self) -> Self {
        self.edits = true;
        self
    }

    pub fn tabs(mut self, tabs: &'a [&'a str], selected: usize) -> Self {
        self.tabs = tabs;
        self.tab = selected;
        self
    }

    /// What a section with tabs draws above them while open, under its header and inside
    /// the body's margins: rows shown whichever tab is open, as Dynamic Range's Method row
    /// (decision 142). A section with no tabs draws it nowhere: its rows are its body's.
    pub fn above_tabs(mut self, above: impl FnOnce(&mut Ui) + 'a) -> Self {
        self.above_tabs = Some(Box::new(above));
        self
    }

    /// Tabs with nothing behind them yet, by index: drawn disabled, with `tip`,
    /// translated, as their tooltip ([`Tabs::disabled`]).
    pub fn disabled_tabs(mut self, tabs: &'a [usize], tip: &'a str) -> Self {
        self.disabled_tabs = (tabs, tip);
        self
    }

    /// Tabs whose content is set, by index: a dot after each name ([`Tabs::marked`]).
    pub fn marked_tabs(mut self, tabs: &'a [usize]) -> Self {
        self.marked_tabs = tabs;
        self
    }

    /// Each tab's tooltip, by index, empty for none ([`Tabs::tips`]).
    pub fn tab_tips(mut self, tips: &'a [&'a str]) -> Self {
        self.tab_tips = tips;
        self
    }

    /// The Show as switch at the tab strip's end, the tab strip's line stopping before it
    /// (`docs/gui.md`, Show as): `shown` is lit, and the switch is drawn disabled while
    /// `second` is false, the tab having one view. Only a section with tabs has it; the
    /// view chosen comes back as [`SectionOutput::show_as`].
    pub fn show_as(mut self, shown: ShownAs, second: bool) -> Self {
        self.show_as = Some((shown, second));
        self
    }

    /// The tool's second view on the Show as switch, a graph unless set: Colour Balance's
    /// colour wheels.
    pub fn second_view(mut self, view: SecondView) -> Self {
        self.second_view = view;
        self
    }

    /// Whether an editing tool's reset button, or a utility's ([`Self::utility_reset`]), can run,
    /// as it can by default: drawn disabled where nothing may change, as an action that
    /// cannot run is.
    pub fn reset(mut self, enabled: bool) -> Self {
        self.reset = enabled;
        self
    }

    /// An editing tool's wand, Lucide's `wand-sparkles`, before its reset (decision 143):
    /// its click reported as [`SectionAction::AutoAdjust`], drawn disabled unless
    /// `enabled`, its tooltip `tip`, translated: what it sets, or why it cannot. Screen
    /// readers hear "Auto adjust" and the section's title (`section-auto-adjust`). Only an
    /// editing tool's header ([`Self::edits`]) draws it.
    pub fn auto_adjust(mut self, tip: impl Into<String>, enabled: bool) -> Self {
        self.auto_adjust = Some((tip.into(), enabled));
        self
    }

    /// The icon buttons the tool declares for its header (`ToolDefinition::header`), `buttons`
    /// in order before its reset, or before its wand where it has one, each as wide as the
    /// others; a click comes back as [`SectionAction::Button`] with its index.
    pub fn buttons(mut self, buttons: Vec<HeaderButton>) -> Self {
        self.buttons = buttons;
        self
    }

    /// A utility with a reset button before its options, named `name`, translated, as
    /// History's header has one, which resets the edit (`docs/history.md`). An
    /// editing tool's reset is its own, so this changes nothing on one.
    pub fn utility_reset(mut self, name: &'a str) -> Self {
        self.utility_reset = Some(name);
        self
    }

    /// A utility with a presets button, named `name`, translated, between its reset and its
    /// options, as the Export tool's header has one (decision 90), able to run as
    /// [`Self::presets`] says and opening [`Self::presets_menu`] where it is given.
    pub fn utility_presets(mut self, name: &'a str) -> Self {
        self.utility_presets = Some(name);
        self
    }

    /// Why a utility's presets button is drawn disabled, translated, its tooltip: the
    /// Import tool's "Presets come in a later version".
    pub fn presets_later(mut self, why: &'a str) -> Self {
        self.presets_later = Some(why);
        self
    }

    /// A utility with ＋, Rows Shown, named `name`, translated, before its presets button and
    /// its options, as the Metadata tool's header has one (decision 110), opening
    /// [`Self::rows_menu`].
    pub fn rows_shown(mut self, name: &'a str) -> Self {
        self.rows_shown = Some(name);
        self
    }

    /// What ＋ opens, `entries` translated: a pull-down of the popup service's whose checked
    /// items keep it open, it opening again at the submenu chosen in, the item chosen coming
    /// back as [`SectionOutput::rows`].
    pub fn rows_menu(mut self, entries: Vec<Entry>) -> Self {
        self.rows_menu = Some(entries);
        self
    }

    /// Whether the presets button can run: drawn disabled while nothing is behind it, as
    /// an action that cannot run is.
    pub fn presets(mut self, enabled: bool) -> Self {
        self.presets = enabled;
        self
    }

    /// Whether the options button can run while it has a menu ([`Self::options_menu`]);
    /// see [`Self::presets`]. An editing tool's with none is drawn disabled whatever this
    /// says.
    pub fn options(mut self, enabled: bool) -> Self {
        self.options = enabled;
        self
    }

    /// The options as a menu its options button opens, `entries` translated, a utility's or
    /// an editing tool's: the item chosen comes back as [`SectionOutput::chosen`], in place
    /// of [`SectionAction::Options`].
    pub fn options_menu(mut self, entries: Vec<Entry>) -> Self {
        self.menu = Some(entries);
        self
    }

    /// The presets as a menu the presets button opens, an editing tool's or a utility's
    /// ([`Self::utility_presets`]), a pull-down of the popup service's whose `entries`,
    /// translated, are built only as it opens, so a
    /// folder they list is read then and not every frame: the item chosen comes back as
    /// [`SectionOutput::preset`], in place of [`SectionAction::Presets`]. It opens only
    /// while the button can run ([`Self::presets`]).
    pub fn presets_menu(mut self, entries: impl FnOnce() -> Vec<Entry> + 'a) -> Self {
        self.presets_menu = Some(Box::new(entries));
        self
    }

    /// Whether the keys that peek (H by default) are held, as the app's actions registry
    /// reports them; the section peeks while it is under the pointer or its header has
    /// focus.
    pub fn peek(mut self, held: bool) -> Self {
        self.peek = held;
        self
    }

    /// Whether the tool renders nothing where its slot does not say so, as an always-on
    /// tool the photo does not run, whose rocker is no button (decision 115): nothing more
    /// is drawn, and screen readers hear "Not applied" (`section-not-applied`) first in the
    /// toggle's description.
    pub fn not_applied(mut self, off: bool) -> Self {
        self.not_applied = off;
        self
    }

    /// What the tool is for, its words translated, which its header's tooltip shows in
    /// place of the plain "Open or close" (`section-toggle`), and screen readers hear as the
    /// header's description (`docs/gui.md`, The header's tooltip).
    pub fn about(mut self, about: About) -> Self {
        self.about = Some(about);
        self
    }

    /// A tool Find Tool… found (decision 96): after its title, in `text_secondary`, where
    /// it lives, `place`, translated: its tab's name, or for a `hidden` one `eye-off` and
    /// Hidden. Screen readers hear "in Adjust" or "hidden" first in the header's
    /// description. Its header is one of the tools found, which ↑ and ↓ move between.
    pub fn found(mut self, place: impl Into<String>, hidden: bool) -> Self {
        self.found = Some((place.into(), hidden));
        self
    }

    /// Draws the section; `body` draws what is inside it while it is open.
    pub fn show(self, ui: &mut Ui, body: impl FnOnce(&mut Ui)) -> SectionOutput {
        self.draw(ui, Some(Box::new(body)))
    }

    /// Draws the header alone, for a section whose header stays at the top of its tab's
    /// scroll area while its body scrolls under it, as History's does: the caller draws the
    /// body apart, while the section is open, with [`section_body`]. A section with tabs
    /// keeps [`Section::show`], which draws them under its header.
    pub fn show_header(self, ui: &mut Ui) -> SectionOutput {
        self.draw(ui, None)
    }

    /// Draws the header, then `body` under it while open; none for a header alone.
    #[expect(
        clippy::too_many_lines,
        reason = "the section's header and body, drawn with their input in the order egui needs them"
    )]
    fn draw(self, ui: &mut Ui, body: Option<Body<'_>>) -> SectionOutput {
        let t = theme(ui.ctx());
        let tr = translator(ui.ctx());
        let mut args = Args::new();
        args.set("section", self.title);
        let say = |id: &str| tr.text_with(id, Some(&args));
        let id = ui.make_persistent_id(("section", self.title));
        let mut output = SectionOutput::default();
        let top = ui.cursor().top();
        let width = ui.available_width();

        let (header, _) =
            ui.allocate_exact_size(vec2(width, t.sizes.section_header), Sense::hover());
        let menu = self.menu;
        let presets_menu = self.presets_menu;
        let mut chosen = None;
        let mut options_id = None;
        let mut preset = None;
        let mut presets_id = None;
        let rows_menu = self.rows_menu;
        let mut rows = None;

        // The buttons, at the header's end, each `sizes.section_button` wide round its icon
        // and a control high, at least a target each way (`header_button`), and
        // `spacing.section_button_gap` apart. The last one's ink, not its box, ends where
        // the rows do (`body_margin`, 12 points): it is ⋯ on every header, Lucide's
        // ellipsis, whose last dot ends 4 of its 24 units inside the icon's box, less half
        // the line drawn round it (`icons::STROKE`, 1.25 points), so 1.7 points inside at
        // 14 and the header's end inset 10.3; a target wider than that ends at the header's
        // end. Their width is worked out before anything is made, so the header is made
        // from its start to its end, the order Tab and screen readers go through it in: the
        // slot, the toggle, then the buttons left to right.
        let icon = Icon::Options.size();
        let narrow = t.sizes.target_of(t.sizes.section_button);
        let ink = (narrow - icon) / 2.0 + 4.0 / 24.0 * icon - STROKE / 2.0;
        let end = (Section::body_margin(&t) - ink).max(0.0);
        let gap = t.spacing.section_button_gap;
        let declared = u8::try_from(self.buttons.len()).unwrap_or(u8::MAX);
        let count: u8 = declared
            + if self.edits {
                3 + u8::from(self.auto_adjust.is_some())
            } else {
                1 + u8::from(self.utility_reset.is_some())
                    + u8::from(self.rows_shown.is_some())
                    + u8::from(self.utility_presets.is_some())
            };
        let buttons_left =
            header.right() - end - f32::from(count) * narrow - f32::from(count - 1) * gap;
        let mut pressed = Vec::new();

        // The slot, at the header's start, first in the focus order. A rocker that is a
        // button is a target of its own, the toggle starting after it; a fixed rocker, one
        // that is no button and an icon are the toggle's, drawn under it.
        let slot_rect = Rect::from_min_size(
            pos2(header.left() + t.spacing.xs, header.top()),
            vec2(t.sizes.section_slot, header.height()),
        );
        let mut toggle_left = header.left() + t.spacing.xxs;
        let mut rocker_id = None;
        let mut slot_icon = None;
        // The header's own ground round a rocker, the toggle's rect not reaching it.
        let mut around = None;
        // Where the title starts after a slot, 8 points on; after the chevron, below.
        let after_slot = slot_rect.right() + t.spacing.m;
        let title_x = match self.slot {
            Some(Slot::Rocker(rocker)) => {
                let button = rocker.is_button();
                if button {
                    // Every point of the header but the slot and the buttons opens and
                    // closes the section: this under the rocker, before the slot, the toggle
                    // after it. It takes no focus, so has no node of its own.
                    let rect = Rect::from_min_max(
                        header.left_top(),
                        pos2(buttons_left - t.spacing.xxs, header.bottom()),
                    );
                    around = Some(ui.interact(rect, id.with("around"), Sense::CLICK));
                }
                // Its own id, so it stays put as sections above it open and close.
                let rocker = rocker.id_salt(id.with("rocker"));
                let response = ui
                    .scope_builder(UiBuilder::new().max_rect(slot_rect), |ui| rocker.show(ui))
                    .inner;
                // A click egui gives it only for being near, outside the slot, is the
                // header's; a key's or a screen reader's is its own.
                let near = response.clicked_by(egui::PointerButton::Primary)
                    && response
                        .interact_pointer_pos()
                        .is_some_and(|at| !slot_rect.contains(at));
                if near {
                    pressed.push(SectionAction::Toggle);
                } else if response.clicked() {
                    pressed.push(SectionAction::Rocker);
                }
                if button {
                    rocker_id = Some(response.id);
                    toggle_left = slot_rect.right();
                }
                Some(after_slot)
            }
            Some(Slot::Icon(icon)) => {
                slot_icon = Some(icon);
                Some(after_slot)
            }
            None => None,
        };

        // The toggle: the chevron or an icon, and the title, the header's whole height for
        // the pointer.
        let toggle_rect = Rect::from_min_max(
            pos2(toggle_left, header.top()),
            pos2(buttons_left - t.spacing.xxs, header.bottom()),
        );
        let toggle = ui.interact(toggle_rect, id, Sense::click());
        // Never in the slot, where a rocker that cannot run, taking no click, lets it through.
        let around_clicked = around.as_ref().is_some_and(|a| {
            a.clicked() && !(a.interact_pointer_pos()).is_some_and(|at| slot_rect.contains(at))
        });
        if toggle.clicked() || around_clicked {
            output.actions.push(SectionAction::Toggle);
        }
        toggle.widget_info(|| WidgetInfo::labeled(Role::Button, true, self.title));
        ui.ctx()
            .accesskit_node_builder(id, |node| node.set_expanded(self.open));
        if self.found.is_some() {
            super::tools_panel::found_header(ui, &toggle);
        }

        // The buttons, left to right, after the toggle in the focus order.
        let buttons = Rect::from_min_max(
            pos2(buttons_left, header.top()),
            pos2(header.right() - end, header.bottom()),
        );
        ui.scope_builder(
            UiBuilder::new()
                .max_rect(buttons)
                .layout(Layout::left_to_right(Align::Center)),
            |ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let name = say("section-options");
                for (i, button) in self.buttons.iter().enumerate() {
                    let mut drawn =
                        header_button(button.icon, &button.name, &t).enabled(button.enabled);
                    if let Some(tip) = &button.tip {
                        drawn = drawn.tip(tip);
                    }
                    if drawn.show(ui).clicked() {
                        pressed.push(SectionAction::Button(i));
                    }
                }
                if self.edits {
                    if let Some((tip, enabled)) = &self.auto_adjust
                        && header_button(Icon::WandSparkles, &say("section-auto-adjust"), &t)
                            .tip(tip)
                            .enabled(*enabled)
                            .show(ui)
                            .clicked()
                    {
                        pressed.push(SectionAction::AutoAdjust);
                    }
                    if header_button(Icon::Reset, &say("section-reset"), &t)
                        .enabled(self.reset)
                        .show(ui)
                        .clicked()
                    {
                        pressed.push(SectionAction::Reset);
                    }
                    let presets_name = say("section-presets");
                    let presets = header_button(Icon::Presets, &presets_name, &t)
                        .enabled(self.presets)
                        .show(ui);
                    match presets_menu {
                        Some(entries) => {
                            presets_id = Some(presets.id);
                            preset = pull_down(ui, &presets, &presets_name, entries);
                        }
                        None if presets.clicked() => pressed.push(SectionAction::Presets),
                        None => {}
                    }
                    match menu {
                        // The tool's own items, where it has any.
                        Some(entries) => {
                            let options = header_button(Icon::Options, &name, &t)
                                .enabled(self.options)
                                .show(ui);
                            options_id = Some(options.id);
                            chosen = pull_down(ui, &options, &name, || entries);
                        }
                        // Drawn disabled while it holds nothing.
                        None => {
                            let none = tr.text("section-options-none");
                            header_button(Icon::Options, &name, &t)
                                .tip(&none)
                                .enabled(false)
                                .show(ui);
                        }
                    }
                } else {
                    // ＋ first, then ↺ and the presets button, as the header reads.
                    if let Some(name) = self.rows_shown {
                        rows = rows_shown(ui, name, rows_menu);
                    }
                    if let Some(reset) = self.utility_reset
                        && header_button(Icon::Reset, reset, &t)
                            .enabled(self.reset)
                            .show(ui)
                            .clicked()
                    {
                        pressed.push(SectionAction::Reset);
                    }
                    if let Some(name) = self.utility_presets {
                        let mut presets =
                            header_button(Icon::Presets, name, &t).enabled(self.presets);
                        if let Some(why) = self.presets_later.filter(|_| !self.presets) {
                            presets = presets.tip(why);
                        }
                        let presets = presets.show(ui);
                        match presets_menu {
                            Some(entries) => {
                                presets_id = Some(presets.id);
                                preset = pull_down(ui, &presets, name, entries);
                            }
                            None if presets.clicked() => pressed.push(SectionAction::Presets),
                            None => {}
                        }
                    }
                    let options = header_button(Icon::Options, &name, &t)
                        .enabled(self.options)
                        .show(ui);
                    options_id = Some(options.id);
                    match menu {
                        Some(entries) => chosen = pull_down(ui, &options, &name, || entries),
                        None if options.clicked() => pressed.push(SectionAction::Options),
                        None => {}
                    }
                }
            },
        );

        let painter = ui.painter();
        if let Some(icon) = slot_icon {
            let side = t.sizes.icon_large;
            icon.paint(
                painter,
                Rect::from_center_size(slot_rect.center(), vec2(side, side)),
                t.colors.text_secondary,
            );
        }
        let x = if let Some(x) = title_x {
            x
        } else {
            let x = toggle_rect.left() + t.spacing.s;
            let chevron = if self.open {
                Icon::ChevronDown
            } else {
                Icon::Chevron
            };
            chevron.paint(
                painter,
                Rect::from_center_size(pos2(x + 6.0, header.center().y), vec2(12.0, 12.0)),
                // `text` while open or lit, `text_secondary` closed.
                icon_colour(&t, true, self.open || icon_lit(painter.ctx(), &toggle)),
            );
            x + 12.0 + t.spacing.s
        };
        // A title too long for the toggle is cut at its end, before the buttons; the
        // tooltip and screen readers have it whole.
        let font = FontId::new(t.text.section_title, FontFamily::Name(fonts::MEDIUM.into()));
        let room = (toggle_rect.right() - x).max(0.0);
        // Where a tool found lives, after its title, given half the room at most: its
        // tab's name, or the eye struck through and Hidden.
        let icon = t.sizes.icon;
        let found = self.found.as_ref().map(|(place, hidden)| {
            let mark = if *hidden { icon + t.spacing.xxs } else { 0.0 };
            let small = FontId::proportional(t.text.small);
            let width = (room / 2.0 - 2.0 * t.spacing.s - mark).max(0.0);
            let place = painter.layout_job(truncated(place, small, width, t.colors.text_secondary));
            (place, *hidden, t.spacing.s + mark)
        });
        // Clear of the buttons by a gap of its own.
        let after = found.as_ref().map_or(0.0, |(place, _, before)| {
            before + place.size().x + t.spacing.s
        });
        let title = painter.layout_job(truncated(
            self.title,
            font,
            (room - after).max(0.0),
            t.colors.text,
        ));
        let cut = title.elided;
        let title_end = x + title.size().x;
        painter.galley(
            pos2(x, header.center().y - title.size().y / 2.0),
            title,
            t.colors.text,
        );
        if let Some((place, hidden, before)) = found {
            let colour = t.colors.text_secondary;
            if hidden {
                let at = pos2(title_end + t.spacing.s + icon / 2.0, header.center().y);
                Icon::EyeOff.paint(
                    painter,
                    Rect::from_center_size(at, vec2(icon, icon)),
                    colour,
                );
            }
            let at = pos2(title_end + before, header.center().y - place.size().y / 2.0);
            painter.galley(at, place, colour);
        }
        if toggle.has_focus() {
            focus_ring(painter, toggle_rect, &t);
        }

        let focused = toggle.has_focus();
        // Its own keys while focused, which the registry leaves to it (a control's arrows):
        // Alt alone, Option on a Mac, since Alt+Shift is a floating panel's (decision 83);
        // each press in the order it came, repeats too.
        if self.movable && focused {
            let moves = ui.input_mut(|i| {
                let mut moves = Vec::new();
                i.events.retain(|event| {
                    let egui::Event::Key {
                        key,
                        pressed: true,
                        modifiers: m,
                        ..
                    } = event
                    else {
                        return true;
                    };
                    let action = match key {
                        egui::Key::ArrowUp => SectionAction::MoveUp,
                        egui::Key::ArrowDown => SectionAction::MoveDown,
                        _ => return true,
                    };
                    let alt_alone = m.alt && !(m.shift || m.ctrl || m.command || m.mac_cmd);
                    if alt_alone {
                        moves.push(action);
                    }
                    !alt_alone
                });
                moves
            });
            output.actions.extend(moves);
        }
        if let Some(about) = &self.about {
            // Its own tooltip, beside the panel, and its words for screen readers; the
            // pointer's claim over the focus's, as only one shows at a time. In Touch mode
            // no hover asks: a long press holds it until the next touch (decision 94).
            let by_touch = crate::mode(ui.ctx()) == Mode::Touch;
            let held = touch::offer(&toggle, Rank::Tip).is_some();
            let asked = if toggle.hovered() && !by_touch {
                Asked::Pointer
            } else if focused && focus_shows(ui.ctx()) {
                Asked::Focus {
                    arrived: toggle.gained_focus(),
                }
            } else {
                Asked::No
            };
            let dismiss = about::dismissed(ui, self.peek);
            if (about::shows(ui, id, asked, dismiss) || held)
                && about::paint(ui, id, about, self.title, header)
            {
                output.actions.push(SectionAction::Guide);
            }
            // Worded only while a screen reader listens: the builder runs only then.
            ui.ctx().accesskit_node_builder(id, |node| {
                node.set_description(about.said(&tr, self.title, cut));
            });
        } else {
            let tip = say("section-toggle");
            drop(toggle.tip(if cut {
                format!("{}\n{tip}", self.title)
            } else {
                tip
            }));
        }
        if self.not_applied {
            let not_applied = tr.text("section-not-applied");
            ui.ctx().accesskit_node_builder(id, |node| {
                let said = match node.description() {
                    Some(tip) => format!("{not_applied}\n{tip}"),
                    None => not_applied,
                };
                node.set_description(said);
            });
        }
        if let Some((place, hidden)) = &self.found {
            let lives = if *hidden {
                tr.text("find-tool-lives-hidden")
            } else {
                let mut args = Args::new();
                args.set("tab", place.as_str());
                tr.text_with("find-tool-lives-in", Some(&args))
            };
            // First, before "Not applied" and what the tool is for.
            ui.ctx().accesskit_node_builder(id, |node| {
                let said = match node.description() {
                    Some(tip) => format!("{lives}\n{tip}"),
                    None => lives,
                };
                node.set_description(said);
            });
        }

        // A header drawn alone while open leaves the hairline to its body, drawn apart
        // ([`section_body`]).
        let apart = self.open && body.is_none();
        if self.open
            && let Some(body) = body
        {
            let margin = Section::body_margin(&t);
            // The strip's row: the tabs, or the Show as switch alone where a tool has one
            // untitled tab.
            let has_strip = !self.tabs.is_empty() || self.show_as.is_some();
            if has_strip {
                // What is above the tabs starts 4 points under the header, as a body with
                // no tabs does, and the tabs right under it.
                let mut start = header.bottom();
                if let Some(above) = self.above_tabs {
                    egui::Frame::new()
                        .inner_margin(Margin {
                            left: margin as i8,
                            right: margin as i8,
                            top: t.spacing.xs as i8,
                            bottom: 0,
                        })
                        .show(ui, |ui| {
                            ui.set_width(width - 2.0 * margin);
                            above(ui);
                        });
                    start = ui.cursor().top();
                }
                // The tabs start on the header's bottom edge, or under what is above them,
                // whatever the item spacing, and hang out by their padding so the first
                // name sits on the content's edge.
                let hang = t.spacing.m;
                let strip = Rect::from_min_max(
                    pos2(header.left() + margin - hang, start),
                    pos2(header.right() - margin, start + t.sizes.row),
                );
                // The switch takes the strip's end, the tabs and their line stopping before it.
                let tabs_end = match self.show_as {
                    Some(_) => strip.right() - ShowAs::width(ui),
                    None => strip.right(),
                };
                if let Some((shown, second)) = self.show_as {
                    output.show_as = ShowAs::new(shown)
                        .second(self.second_view)
                        .enabled(second)
                        .show(ui, strip);
                }
                let chosen = ui
                    .scope_builder(
                        UiBuilder::new().max_rect(Rect::from_min_max(
                            strip.min,
                            pos2(tabs_end, strip.bottom()),
                        )),
                        |ui| {
                            let (disabled, tip) = self.disabled_tabs;
                            Tabs::new(&say("section-tabs"), self.tabs, self.tab)
                                .disabled(disabled, tip)
                                .marked(self.marked_tabs)
                                .tips(self.tab_tips)
                                .hang(hang)
                                .show(ui)
                        },
                    )
                    .inner;
                ui.add_space(t.spacing.m);
                if let Some(i) = chosen {
                    pressed.push(SectionAction::Tab(i));
                }
            }
            egui::Frame::new()
                .inner_margin(Margin {
                    left: margin as i8,
                    right: margin as i8,
                    // Without a strip the body starts 4 points under the header, outside
                    // its band.
                    top: if !has_strip { t.spacing.xs as i8 } else { 0 },
                    bottom: t.spacing.m as i8,
                })
                .show(ui, |ui| {
                    ui.set_width(width - 2.0 * margin);
                    // Where the section starts, for a list in its body ([`section_list`]).
                    ui.data_mut(|d| d.insert_temp(section_top_id(), top));
                    body(ui);
                    ui.data_mut(|d| d.remove::<f32>(section_top_id()));
                });
        }

        let bottom = ui.cursor().top();
        if !apart {
            ui.painter().hline(
                header.x_range(),
                bottom - t.shape.hairline / 2.0,
                Stroke::new(t.shape.hairline, t.colors.separator),
            );
        }

        // Holding H shows the photo without the section under the pointer, its header and
        // body only; the registry leaves typing alone.
        let hovered = ui.rect_contains_pointer(Rect::from_min_max(
            pos2(header.left(), top),
            pos2(header.right(), bottom),
        ));
        output.chosen = chosen;
        output.preset = preset;
        output.presets = presets_id;
        output.rows = rows;
        output.options = options_id;
        output.header = Some(id);
        output.focused = focused;
        output.rocker = rocker_id;
        output.peeking = self.peek && (hovered || focused);
        if output.peeking {
            ui.painter().rect_filled(
                header.shrink2(vec2(0.0, 2.0)),
                t.shape.radius,
                t.colors.accent_subtle.gamma_multiply(theme::PEEK),
            );
        }
        output.actions.append(&mut pressed);
        output
    }
}

/// A header's button for `icon`, `name`: `sizes.section_button` wide round its icon and a
/// control high, and at least a target each way.
fn header_button<'a>(icon: Icon, name: &'a str, t: &crate::Theme) -> IconButton<'a> {
    let s = &t.sizes;
    IconButton::new(icon, name)
        .width(s.target_of(s.section_button))
        .size(s.target_of(s.control))
}

/// A utility's ＋, `name`, opening `entries` as a pull-down, and the item chosen in it this
/// frame. Drawn here, a choice opens it again at the submenu it was chosen in, the next
/// frame, from the entries that frame gives, so a row shown or hidden is checked or not as
/// the menu stays. The native menu, which opens at its top whatever submenu is asked,
/// closes on a choice, as any native menu does.
fn rows_shown(ui: &mut Ui, name: &str, entries: Option<Vec<Entry>>) -> Option<String> {
    let t = theme(ui.ctx());
    let button = header_button(Icon::Plus, name, &t)
        .enabled(entries.is_some())
        .show(ui);
    let entries = entries?;
    let reopen_id = button.id.with("reopen");
    let reopen = ui.data_mut(|d| d.remove_temp::<String>(reopen_id));
    if let Some(submenu) = reopen {
        let request = crate::popup::Request::pull_down(button.rect, name, entries.clone())
            .expanded(submenu)
            .opened_by(button.id);
        crate::popup::open(ui.ctx(), crate::popup::button_menu(button.id), request);
    }
    let found = entries.clone();
    let chosen = pull_down(ui, &button, name, || entries)?;
    let request = crate::popup::Request::pull_down(button.rect, name, found.clone());
    if crate::popup::is_native(ui.ctx(), &request) {
        return Some(chosen);
    }
    let submenu = found.iter().find_map(|entry| match entry {
        Entry::Submenu(submenu) if holds(&submenu.entries, &chosen) => Some(submenu.id.clone()),
        _ => None,
    });
    if let Some(submenu) = submenu {
        ui.data_mut(|d| d.insert_temp(reopen_id, submenu));
        ui.ctx().request_repaint();
    }
    Some(chosen)
}

/// Whether `entries` hold an item `id`.
fn holds(entries: &[Entry], id: &str) -> bool {
    entries
        .iter()
        .any(|entry| matches!(entry, Entry::Item(item) if item.id == id))
}

/// The body of a section whose header is drawn apart ([`Section::show_header`]): its rows
/// inside the body's margins, as [`Section::show`] lays them out under a header with no
/// tabs, and the section's hairline after them.
pub fn section_body<R>(ui: &mut Ui, body: impl FnOnce(&mut Ui) -> R) -> R {
    let t = theme(ui.ctx());
    let margin = Section::body_margin(&t);
    let width = ui.available_width();
    let left = ui.cursor().left();
    let inner = egui::Frame::new()
        .inner_margin(Margin {
            left: margin as i8,
            right: margin as i8,
            top: t.spacing.xs as i8,
            bottom: t.spacing.m as i8,
        })
        .show(ui, |ui| {
            ui.set_width(width - 2.0 * margin);
            body(ui)
        })
        .inner;
    let bottom = ui.cursor().top();
    ui.painter().hline(
        left..=left + width,
        bottom - t.shape.hairline / 2.0,
        Stroke::new(t.shape.hairline, t.colors.separator),
    );
    inner
}

/// A list scrolling inside a section's body: every scrolling area inside a tool is one,
/// so they all look and behave alike. It is as high as what `add` draws, ending right after
/// its last row, and scrolls once its section would grow past two thirds of the Tools
/// panel's body ([`super::PanelBody`]), its header and what is above the list included;
/// outside one, past `sizes.section_list`. Its scroll bar is egui's floating one in the
/// quiet bar's colours ([`super::quiet_scroll`]), drawn in the body's end margin
/// ([`Section::body_margin`]), clear of the rows: hidden until the pointer is over the list
/// and the content is taller than it, then a thin thumb on its `sunken` track, as wide as
/// the Tools panel's under the pointer and while dragged. Call it inside a section's body
/// ([`Section::show`]); `id_salt` tells it from another list there.
pub fn section_list<R>(
    ui: &mut Ui,
    id_salt: impl std::hash::Hash + std::fmt::Debug,
    add: impl FnOnce(&mut Ui) -> R,
) -> R {
    let t = theme(ui.ctx());
    let margin = Section::body_margin(&t);
    let width = ui.available_width();
    // The section's header and rows above the list, and the body's bottom margin under it.
    let around = ui
        .data(|d| d.get_temp::<f32>(section_top_id()))
        .map_or(0.0, |top| ui.cursor().top() - top)
        + t.spacing.m;
    let cap = super::tools_panel::panel_height(ui.ctx()).map_or(t.sizes.section_list, |height| {
        (height * 2.0 / 3.0 - around)
            .round()
            .max(t.sizes.panel_line)
    });
    // Drawn into the end margin too, for the bar; the body takes only what the rows did.
    let mut list = ui.new_child(
        UiBuilder::new()
            .max_rect(Rect::from_min_size(
                ui.cursor().min,
                vec2(width + margin, cap),
            ))
            .layout(*ui.layout()),
    );
    list.spacing_mut().scroll = egui::style::ScrollStyle {
        bar_width: ui.spacing().scroll.bar_width,
        // The quiet thumb's colours, not the text's.
        foreground_color: false,
        ..egui::style::ScrollStyle::floating()
    };
    let area = egui::ScrollArea::vertical()
        .id_salt(id_salt)
        .auto_shrink([false, true])
        .max_height(cap)
        .content_margin(Margin {
            right: margin as i8,
            ..Margin::ZERO
        });
    let out = super::quiet_scroll(&mut list, area, add);
    ui.allocate_exact_size(vec2(width, list.min_rect().height()), Sense::hover());
    out
}

fn section_top_id() -> egui::Id {
    egui::Id::unique("apertrust-ui section top")
}
