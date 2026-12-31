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

//! The Browser as the app draws it (`docs/gui.md`, The Browser): the open folder's photos
//! or those opened alone, their thumbnails asked for and drawn, what a click, a key or a
//! cell's rating asks sent through the session, and the thumbnail's and the Browser's own
//! right-click menus (decision 91).

use std::path::PathBuf;

use apertrust_engine::session::Command;
use apertrust_engine::session::library::EditState;
use apertrust_ui::components::{
    Browser, BrowserAction, CellMenu, SpaceMenu, Thumb, ThumbnailShape,
};
use eframe::egui;

use crate::actions::{ActionId, State};
use crate::menus::{Opened, context_popup};
use crate::mirror::Mirror;
use crate::opening::stay_closed;
use crate::shell::PanelPlace;
use crate::{App, actions, collections, folder, help, menus, rating, selection, thumbnails};

impl App {
    /// The Browser in its panel, `frame`, cut by a bottom sheet under it
    /// ([`PanelPlace::cut`]), hidden from screen readers where `covered` (decision 114): its
    /// room and the action it asked for. Under a sheet at full height, `under_sheet`, it is
    /// not drawn: it has no room there, and its controls would still take the focus.
    pub(crate) fn browser_panel(
        &mut self,
        ui: &mut egui::Ui,
        frame: egui::Panel,
        place: &PanelPlace<'_>,
        (covered, under_sheet): (bool, bool),
        lines: usize,
    ) -> (egui::Rect, Option<ActionId>) {
        if under_sheet {
            return (egui::Rect::NOTHING, None);
        }
        let shown = frame.show(ui, |ui| {
            crate::hide_from_readers(ui, covered);
            place.cut(ui, |ui| self.browser(ui, lines))
        });
        (shown.response.rect, shown.inner)
    }

    /// The Browser: the open folder's photos, in the browser bar's sort, the photo open the
    /// active cell and the selected ones marked; a click or Enter opens one, Ctrl and
    /// Shift-click select ([`selection::browse`]). Drawn unless the `browser` action hid it, empty
    /// with no folder (`docs/gui.md`, The Browser), and holding the photos open alone, just them,
    /// the active one's cell active. In Touch mode an open folder's browser bar holds Select mode's
    /// toggle, and while it is on a tap or a slide selects (decision 94). In Grid it covers the
    /// Viewer, a double-click or Enter on a cell showing its photo there. Each cell draws its
    /// thumbnail once it has come, and those in sight without one are asked for (`thumbnails.rs`),
    /// a photo alone's from its own file, nothing of its folder read. A cell's right-click, or its
    /// menu keys, opens its photo's menu, the photo made active first unless it is already
    /// ([`App::thumbnail_menu`]); a right-click on its empty space, or the menu keys with no cell
    /// focused, opens its own ([`browser_menu`]). Returns the action a choice in the browser bar's
    /// menus, its Labels, the cell's menu or the Browser's own runs; Help in the bar's options or
    /// its own menu asks for the Browser's page of the Apertrust Guide (decision 97).
    pub(crate) fn browser(&mut self, ui: &mut egui::Ui, lines: usize) -> Option<ActionId> {
        self.thumbnails.sync(ui.ctx(), &self.mirror.folder);
        let browser = self.shell.browser;
        self.mirror.folder.sort(browser.sort);
        // A thumbnail filling its square is cut at its longer side, so a 3:2 photo's
        // shorter side must cover the square.
        let fills = browser.thumbnail_shape == ThumbnailShape::FillSquare;
        let side = browser.thumbnails.side() * if fills { 1.5 } else { 1.0 };
        let size = thumbnails::size_for(side, ui.pixels_per_point());
        let selecting = self.selecting();
        // Help in the browser bar's options rests where it cannot run, saying why.
        let help_why = help::why_not(&self.shell.help, ui.ctx());
        let grid = self.shell.grid.on;
        let (picked, asked, bar, menu, space, rated, select_mode, entered, focused) = {
            let mirror = &self.mirror;
            let textures = &self.thumbnails;
            let listing = match &mirror.folder.folder {
                folder::Folder::Open(listing) => Some(listing),
                _ => None,
            };
            let active = mirror.folder.active_shown();
            let empty = collections::Empty::of(&mirror.folder.folder);
            let (says, hint) = (empty.browser_says(ui.ctx()), empty.browser_hint(ui.ctx()));
            let photos = mirror.folder.photos();
            let order = mirror.folder.order();
            let path = |i: usize| match (listing, &mirror.folder.folder) {
                (Some(listing), _) => Some(listing.path.join(&photos[order[i]].name)),
                (None, folder::Folder::Alone { paths, .. }) => paths.get(order[i]).cloned(),
                _ => None,
            };
            let thumb = |i: usize| Thumb {
                selected: path(i).is_some_and(|path| mirror.is_selected(&path)),
                ..cell_thumb(&mirror.folder, textures, order[i], size)
            };
            let mut panel = Browser::new(order.len(), active, thumb)
                .sort(browser.sort)
                .size(browser.thumbnails)
                .lines(lines)
                .position(self.shell.browser_place(ui.ctx()))
                .kept(browser.position)
                .labels(browser.labels)
                .square(fills)
                .grid(grid)
                // Photos opened alone are no collection the session selects in.
                .several(listing.is_some())
                .help_unavailable(help_why.as_deref());
            if listing.is_some() {
                // Select mode is offered where several photos can be selected.
                panel = panel.select_mode(selecting);
            }
            let (selected, total) = browser_count(mirror);
            panel = panel.count(selected, total);
            if let Some(says) = &says {
                panel = panel.empty(says);
            }
            if let Some(hint) = &hint {
                panel = panel.empty_hint(hint);
            }
            let output = panel.show(ui);
            // The photos' paths in the Browser's order, which a gesture's index counts. A
            // cell's menu opens its photo first unless it is the active one (decision 91).
            let menu = output.menu;
            let opens = (menu.as_ref()).and_then(|menu| made_active(menu.photo, active));
            // A cell's first line rates the selection where the cell is one of several
            // selected (decision 37), else that cell's photo alone, from its own rating, as a
            // batch of one where it is not the active photo, never opening it (decision 110).
            let several = mirror.selected_count() > 1;
            let rated = output.cell.map(|(i, action)| {
                let in_selection = several && path(i).is_some_and(|p| mirror.is_selected(&p));
                (i, path(i), action, photos[order[i]].rating, in_selection)
            });
            let picked = (output.action.is_some() || opens.is_some()).then(|| {
                let paths: Vec<PathBuf> = (0..order.len()).filter_map(path).collect();
                (output.action, opens, paths, listing.is_none())
            });
            let shown = order.get(output.shown).unwrap_or_default();
            let asked = (self.thumbnails_asked).command(&mirror.folder, shown, size);
            let bar = (output.bar.map(|chosen| ActionId(chosen.id())))
                .or(output.help.then_some(ActionId::HELP));
            let space = output.space_menu;
            let (entered, focused) = (output.entered, output.focused);
            let select_mode = output.select_mode;
            (
                picked,
                asked,
                bar,
                menu,
                space,
                rated,
                select_mode,
                entered,
                focused,
            )
        };
        if let Some(on) = select_mode {
            self.shell.set_select_mode(on);
        }
        if let Some((i, Some(photo), action, own, in_selection)) = rated {
            let cell = rating::Cell {
                action,
                photo,
                own,
                active: self.mirror.folder.active_shown() == Some(i),
                in_selection,
            };
            let batched = selection::batched(&self.mirror);
            if let Some(command) = rating::cell_command(cell, self.mirror.rateable(), batched) {
                self.send_rating(command);
            }
        }
        if let Some(asked) = asked {
            self.session.send(Command::Library(asked));
        }
        if let Some((action, opens, order, alone)) = picked {
            let session = &self.session;
            let send = &mut |command| session.send(command);
            if let Some(action) = action {
                if action == BrowserAction::ClearSelection {
                    stay_closed(&mut self.reopening, &mut self.remembered);
                }
                let waiting = &mut self.opening_first;
                selection::browse(action, &order, alone, waiting, &mut self.mirror, send);
            }
            if let Some(i) = opens {
                selection::open_for_menu(i, &order, alone, &mut self.mirror, send);
            }
        }
        // A double-click or Enter in Grid opens the photo and shows it in the Viewer
        // (`docs/gui.md`, Grid).
        if grid && entered {
            self.shell.set_grid(false);
            ui.ctx().request_repaint();
        }
        self.shell.grid.focused = grid && focused;
        // A slide in Select mode is sent as the finger lifts, one change of the selection.
        if !ui.input(|input| input.pointer.primary_down()) {
            let session = &self.session;
            selection::slide_ended(&mut self.mirror, &mut |command| session.send(command));
        }
        let id = ui.make_persistent_id("thumbnail menu");
        let chosen = self.thumbnail_menu(ui.ctx(), id, menu);
        let id = ui.make_persistent_id("browser menu");
        let state = self.state(ui.ctx());
        let own = browser_menu(ui.ctx(), id, space, self.shell.bound(), &state);
        // Help, from the browser bar's options or the Browser's own menu, opens its page.
        let chosen = bar.or(chosen).or(own);
        self.shell.place_help(chosen, help::Place::Browser)
    }

    /// A thumbnail's menu (decision 91), the popup `id`, asked for on a cell this frame by
    /// `asked`, its photo opened first by [`App::browser`] where it was not the active one:
    /// opened as the photo's menu is, Reset hidden while several photos are selected, drawn
    /// while open; returns the action of the item chosen in it.
    fn thumbnail_menu(
        &mut self,
        ctx: &egui::Context,
        id: egui::Id,
        asked: Option<CellMenu>,
    ) -> Option<ActionId> {
        let opened = asked.map(|menu| Opened {
            place: menus::Place::Open(apertrust_tools::Place::Thumbnail),
            target: menus::Target::Selection,
            anchor: egui::Rect::from_min_size(menu.at, egui::Vec2::ZERO),
            opener: Some(menu.cell),
        });
        // The menu acts on the selection, which the shell's state counts (`State::photos`).
        let selected = self.mirror.selected_count();
        let state = self.state(ctx);
        let asked = self.mirror.photo.asked();
        let chosen = context_popup(ctx, id, opened, self.shell.bound(), &state, asked);
        chosen.and_then(|chosen| menus::chosen_on_thumbnail(chosen, selected))
    }
}

/// The photo a thumbnail's menu makes active as it opens, by a right-click or its keys
/// (decision 91): its cell's, `photo`, unless it is the `active` one, opened as a click on
/// its cell opens it, so the menu acts on the photo it was opened on.
pub(crate) fn made_active(photo: usize, active: Option<usize>) -> Option<usize> {
    (active != Some(photo)).then_some(photo)
}

/// The Browser's own menu (decision 91), the popup `id`, asked for this frame by `asked`
/// on its empty space or from the keys with no cell focused: Select All, Select None and
/// the browser bar's options, built from `bound`'s actions and keys and `state`
/// (`menus::Place::Browser`), drawn while open; returns the action of the item chosen in
/// it.
pub(crate) fn browser_menu(
    ctx: &egui::Context,
    id: egui::Id,
    asked: Option<SpaceMenu>,
    bound: actions::Bound<'_>,
    state: &State,
) -> Option<ActionId> {
    let opened = asked.map(|menu| Opened {
        place: menus::Place::Browser,
        target: menus::Target::App,
        anchor: egui::Rect::from_min_size(menu.at, egui::Vec2::ZERO),
        opener: menu.opener,
    });
    context_popup(ctx, id, opened, bound, state, None)
}

/// The Browser's cell of the photo at `at` in `folder`'s listing, unselected, its thumbnail
/// at `size` pixels: the picture `textures` made of it, or No preview yet where it came with
/// none (`GridCell::no_preview`), for a folder's photos and photos opened alone alike.
pub(crate) fn cell_thumb<'a>(
    folder: &'a folder::FolderState,
    textures: &thumbnails::Textures,
    at: usize,
    size: u32,
) -> Thumb<'a> {
    let photo = &folder.photos()[at];
    let key = folder.key(at);
    Thumb {
        name: &photo.name,
        edited: matches!(photo.edit, EditState::Edited),
        status: folder::status(&photo.edit, folder.card().is_some()),
        selected: false,
        picture: textures.picture(&key, size),
        no_preview: (folder.thumbnail(&key, size)).is_some_and(|kept| kept.image.is_none()),
        rating: Some(rating::cell(photo.rating)),
    }
}

/// What the browser bar counts (`Browser::count`): the photos selected, as the cells mark
/// them, and the photos the Browser shows, as many as its cells.
pub(crate) fn browser_count(mirror: &Mirror) -> (usize, usize) {
    (mirror.selected_count(), mirror.folder.order().len())
}
