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

//! What the open folder looks like (`docs/gui.md`, The Tools panel, The Viewer's states):
//! the Photos tab's Collections section in folder mode's form (decision 73), its top line
//! with the recents and ＋, its Folders group the open folder's tree, and the empty states
//! of the Viewer and the Browser. Both draw from the mirror's [`Folder`] and say what the
//! person asked for as [`Asked`]s, which the app carries out.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use apertrust_tools::Widget;
use apertrust_tools::utility::UtilityDefinition;
use apertrust_ui::components::{
    Button, ChoiceBox, CollapsibleGroup, IconButton, context_menu, focus_ring_centred, middle_cut,
    pull_down, section_list,
};
use apertrust_ui::i18n::{Args, Translator};
use apertrust_ui::popup::{self, Entry, Item, Submenu};
use apertrust_ui::{Icon, theme, tr, translator};
use eframe::egui::{self, Align, Layout, Rect, Sense, UiBuilder, pos2, vec2};

use crate::folder::Folder;
use crate::format::{home_relative, last_part};
use crate::recents::OpenKind;
use crate::reveal;
use crate::tool_panel::header::Pressed;
use crate::tool_panel::utility::{self, Context, Request, UtilityTool, own_first};

/// Collections' id (decision 73), by which settings keep whether its section is open, and
/// under which they keep its groups.
pub const ID: &str = "collections";

/// The Folders group's id inside Collections.
pub const FOLDERS: &str = "folders";

/// Whether Folders is open when settings have not kept it otherwise: in folder mode it is
/// Collections' one group.
pub const FOLDERS_OPEN: bool = true;

/// Whether Collections and its Folders are open, as settings keep them.
#[derive(Clone, Copy, Debug)]
pub struct Open {
    pub collections: bool,
    pub folders: bool,
}

/// What the person asked for.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Asked {
    /// File › Open Folder…'s dialog.
    OpenFolder,
    /// File › Open…'s dialog.
    OpenFiles,
    /// Import…, after ＋ or ＋'s first item: the Import sheet (decision 90).
    Import,
    /// A recent folder, or a photo alone's folder by Open This Folder, opened at once: a way
    /// in, which makes it the tree's root.
    Open(PathBuf),
    /// A folder in the tree, the root or one inside it, chosen: the Browser shows its
    /// photos, and the tree keeps its root.
    Choose(PathBuf),
    /// Collections' header: open or close it.
    Toggle,
    /// The Folders group's row: open or close it.
    ToggleFolders,
    /// A folder's row in the tree: show its subfolders under it, or hide them.
    ToggleTree(PathBuf),
    /// A folder open in the tree whose subfolders are not listed: ask the library, once an
    /// open (`FolderState::ask_inside`).
    Ask(PathBuf),
    /// Try Again under a folder whose subfolders could not be listed.
    Retry(PathBuf),
    /// Show in Finder, Collections' option: the tree's root opened in the platform's file
    /// manager; and the Metadata tool's Folder row's, the folder several photos share.
    Reveal(PathBuf),
    /// Show in Folder, a folder row's: the folder shown in its parent; and the Metadata
    /// tool's Folder row's, one photo's file shown in its folder.
    ShowInFolder(PathBuf),
    /// Remove from the List: a missing recent taken out of the recents.
    Remove(PathBuf),
    /// Locate…: the platform's folder dialog, asking where a missing recent went.
    Locate(PathBuf),
    /// Clear Menu, the recents' list's last item: File › Open Recent's own, which empties
    /// the one list of recents both show.
    ClearRecents,
}

/// A recent: its open kind, which names it ([`OpenKind::label`]), its path, and why it
/// cannot be opened, if it cannot.
#[derive(Clone, Copy, Debug)]
pub struct Recent<'a> {
    pub kind: OpenKind,
    pub path: &'a Path,
    pub missing: Option<Missing<'a>>,
}

/// Why a recent folder is drawn disabled.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Missing<'a> {
    /// Its opening failed this run, for this reason.
    Failed(&'a str),
    /// A check of the recents found it gone ([`crate::recents`]).
    Gone,
}

/// The keys of the two ways to open, as the platform writes them, where the keymap has any.
#[derive(Clone, Debug, Default)]
pub struct Keys {
    pub folder: Option<String>,
    pub files: Option<String>,
    pub import: Option<String>,
}

/// What the Viewer says while no photo is open.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Empty<'a> {
    /// Nothing is open. The start window takes the main window's place then
    /// (`crate::start`), but for the moments the main window waits with nothing open: Open
    /// With's files looked at as the app starts, and the alert refusing them; a fallback the
    /// main window shows there, "No folder open".
    Start,
    /// The folder is being read.
    Reading(&'a Path),
    /// It could not be read, or its reading was cancelled (`None`).
    Failed(&'a Path, Option<&'a str>),
    /// It has no raws: whether its listing found subfolders, as Collections' tree shows
    /// them under it.
    NoRaws { subfolders: bool },
    /// It has photos, and none is open.
    NoneChosen,
}

impl<'a> Empty<'a> {
    /// What `folder` makes of an empty Viewer.
    pub fn of(folder: &'a Folder) -> Empty<'a> {
        match folder {
            Folder::None => Empty::Start,
            Folder::Opening { path } => Empty::Reading(path),
            Folder::Failed { path, reason } => Empty::Failed(path, reason.as_deref()),
            Folder::Open(listing) if !listing.done => Empty::Reading(&listing.path),
            Folder::Open(listing) if listing.photos.is_empty() => Empty::NoRaws {
                subfolders: !listing.subfolders.is_empty(),
            },
            Folder::Open(_) | Folder::Alone { .. } => Empty::NoneChosen,
        }
    }

    /// What the Browser says with it: "No photos available" where the folder has no raws,
    /// and nothing else, since it is empty in every other state, as gui.md has it.
    pub fn browser_says(&self, ctx: &egui::Context) -> Option<String> {
        match self {
            Empty::NoRaws { .. } => Some(translator(ctx).text("folder-empty")),
            _ => None,
        }
    }

    /// The Browser's hint under what it says: where the folder with no raws has
    /// subfolders, to choose one in Collections; else none.
    pub fn browser_hint(&self, ctx: &egui::Context) -> Option<String> {
        match self {
            Empty::NoRaws {
                subfolders: true, ..
            } => Some(translator(ctx).text("folder-empty-hint")),
            _ => None,
        }
    }
}

fn with_folder(ctx: &egui::Context, id: &str, folder: &str) -> String {
    let mut args = Args::new();
    args.set("folder", folder);
    translator(ctx).text_with(id, Some(&args))
}

/// What Collections draws from: the active folder and the tree's root, the recents, which
/// of its parts are open and the keys of the two ways to open.
pub struct Collections<'a> {
    /// The active folder, whose photos the Browser shows.
    pub folder: &'a Folder,
    /// The tree's root, the folder a way in opened, which stays as folders are chosen in the
    /// tree (`FolderState::root`).
    pub root: Option<&'a Path>,
    /// The raws in each folder of the tree as far as they are known, by path: the root's
    /// from its listing, the others' as the tree's walk has counted them
    /// (`FolderState::counts`).
    pub counts: &'a HashMap<PathBuf, usize>,
    /// The recents' folders, newest first.
    pub recent: &'a [Recent<'a>],
    pub open: Open,
    /// The folders the person opened (true) or closed (false) in the tree this run; the root
    /// starts open and the others closed.
    pub tree: &'a BTreeMap<PathBuf, bool>,
    /// The subfolders of the folders in the root's tree as the library listed them, by path,
    /// or why it could not.
    pub inside: &'a HashMap<PathBuf, Result<Vec<String>, String>>,
    pub keys: &'a Keys,
    /// The person's home folder, which tooltips write as `~`.
    pub home: Option<&'a Path>,
    /// Whether Import… can run now: no dialog or sheet is up.
    pub import: bool,
    /// What Import…'s dot says while a card with new photos is in, translated:
    /// "EOS_DIGITAL: 214 new photos" (decision 85).
    pub card: Option<&'a str>,
}

use crate::tree_row::{LEVEL_INDENT, ROW_ICON};

/// The active folder: open, or being opened.
fn shown(folder: &Folder) -> Option<&Path> {
    match folder {
        Folder::Open(listing) => Some(&listing.path),
        Folder::Opening { path } => Some(path),
        Folder::None | Folder::Failed { .. } | Folder::Alone { .. } => None,
    }
}

impl Collections<'_> {
    /// The photo count of the folder at `path` where it is known: the active folder's once
    /// its listing has given every photo, else as the root's listing or the tree's walk
    /// counted it; none for a folder the walk has not reached.
    fn count(&self, path: &Path) -> Option<usize> {
        match self.folder {
            Folder::Open(listing) if listing.path == path && listing.done => {
                Some(listing.photos.len())
            }
            _ => self.counts.get(path).copied(),
        }
    }

    /// The subfolders of the folder at `path`, as far as they are known: the active
    /// folder's from its listing, the others' as the library listed them.
    fn subfolders(&self, path: &Path) -> Option<Inside<'_>> {
        match self.folder {
            Folder::Open(listing) if listing.path == path => {
                Some(Inside::Listed(&listing.subfolders))
            }
            _ => self.inside.get(path).map(Inside::of),
        }
    }
}

/// Collections' declaration, among the utilities (decision 93).
pub fn declared() -> &'static UtilityDefinition {
    apertrust_tools::utility::utility(ID).expect("Collections is built in")
}

/// Collections as a utility tool (decision 93), the Photos tab's first (decision 73), in
/// folder mode's form: its page two custom rows, which the page drawer draws through its
/// body: its top line (`Widget::CollectionsTopLine`), what is open, a box listing the
/// recents to choose from, with ＋ beside it; then its Folders
/// (`Widget::CollectionsGroups`), its group, the tree of the folder opened, its root, with
/// nothing above it, scrolling under the top line. Its header is every tool's; its ⋯ holds
/// its own items, not yet declared ([`options`]). Folders is open or closed as
/// `collections.open` says. Albums and Smart albums join Folders with the library (Phase
/// 5); folder mode never shows them.
///
/// For photos alone, as the wireframe's one-photo column draws it, the top line names the
/// active photo and Folders holds Open This Folder alone.
///
/// What it draws is the frame's, as the app gives it: the mirror's folder and the recents,
/// the tree's open folders, the keys and the home folder. The context's mirror holds the
/// folder too; the recents, the keys and the home folder are in neither the mirror nor the
/// settings, so Collections keeps every input here until that is settled.
impl UtilityTool for Collections<'_> {
    type Action = Asked;

    fn definition(&self) -> &'static UtilityDefinition {
        declared()
    }

    fn body(&mut self, widget: Widget, ui: &mut egui::Ui, cx: &mut Context<'_>) -> Vec<Asked> {
        let mut actions = Vec::new();
        match widget {
            // The section's body has a tool's margins: the top line starts 4 points under
            // the header and 12 in from the sides, as a tool's first row does, its rows
            // with no space between them.
            Widget::CollectionsTopLine => {
                ui.spacing_mut().item_spacing.y = 0.0;
                top_line(ui, self, &mut actions);
            }
            // Its groups grow with the tree up to the list's cap, then scroll under the top
            // line.
            Widget::CollectionsGroups => {
                ui.spacing_mut().item_spacing.y = 0.0;
                section_list(ui, "collections groups", |ui| {
                    let group = cx.words.text("collections-folders");
                    let toggled = CollapsibleGroup::new(&group, self.open.folders)
                        .show(ui, |ui| tree(ui, self, &mut actions));
                    if toggled {
                        actions.push(Asked::ToggleFolders);
                    }
                });
            }
            _ => {}
        }
        actions
    }

    /// Its own items first ([`options`]).
    fn options(&self, declared: Vec<Entry>, cx: &Context<'_>) -> Vec<Entry> {
        own_first(options(cx.words, self), declared)
    }

    /// Its header's toggle and its own items as Collections' actions ([`pressed`]).
    fn pressed(&mut self, pressed: Pressed, _cx: &Context<'_>, out: &mut utility::Asked) {
        match pressed {
            Pressed::Run(id) => out.run.push(id),
            pressed => out
                .requests
                .extend(self::pressed(self, &pressed).map(Request::Collections)),
        }
    }

    fn rows_asked(&mut self, actions: Vec<Asked>, out: &mut utility::Asked) {
        out.requests
            .extend(actions.into_iter().map(Request::Collections));
    }
}

/// Collections' own items in its ⋯, not yet declared as registry actions (decision 93
/// leaves them open): Show in Finder, which shows the root, what the top line names, or the
/// active photo alone in its folder; for photos alone Open This Folder before it.
fn options(words: &Translator, collections: &Collections<'_>) -> Vec<Entry> {
    let open = collections.root.is_some();
    let alone = alone(collections.folder);
    let reveal = Item::new(REVEAL, words.text(reveal::FILE_MANAGER.show_message()))
        .enabled(open || alone.is_some());
    let mut options = vec![Entry::Item(reveal)];
    if alone.is_some() {
        let this = Item::new(OPEN_THIS_FOLDER, words.text("collections-open-this-folder"));
        options.insert(0, Entry::Item(this));
    }
    options
}

/// What Collections' header asked for, `pressed`, as Collections' actions: its toggle, and
/// its own ⋯ items ([`options`]).
pub fn pressed(collections: &Collections<'_>, pressed: &Pressed) -> Option<Asked> {
    let alone = alone(collections.folder);
    match (pressed, collections.root, alone) {
        (Pressed::Toggle, _, _) => Some(Asked::Toggle),
        (Pressed::Own(id), Some(root), _) if id == REVEAL => Some(Asked::Reveal(root.to_owned())),
        (Pressed::Own(id), None, Some((photo, _))) if id == REVEAL => {
            Some(Asked::ShowInFolder(photo.to_owned()))
        }
        (Pressed::Own(id), _, Some((_, folder))) if id == OPEN_THIS_FOLDER => {
            Some(Asked::Open(folder.to_owned()))
        }
        _ => None,
    }
}

/// Collections' own ⋯ items' ids, as they answer.
const REVEAL: &str = "reveal";
const OPEN_THIS_FOLDER: &str = "open-this-folder";

/// The active one of the photos alone and its folder, which Open This Folder opens.
fn alone(folder: &Folder) -> Option<(&Path, &Path)> {
    crate::folder::alone_active(folder)
}

/// What the top line's box says, as the wireframe draws it: the folder opened, the tree's
/// root, by its label, "Folder: 2026-10 Lisbon" ([`OpenKind::label`]), whichever folder in
/// its tree is chosen, its name alone cut in its middle to fit `width` in `font`, so the
/// kind always shows, its count on its row in the tree; that it is being read; the name of
/// the active photo alone; or, with none open or the last open failed, that none is.
/// Returns it cut, and whole.
fn open_line(
    ctx: &egui::Context,
    painter: &egui::Painter,
    collections: &Collections<'_>,
    font: &egui::FontId,
    width: f32,
) -> (String, String) {
    let words = translator(ctx);
    // The root is read while it is the active folder and its last chunk has not come.
    let reading = match collections.folder {
        Folder::Open(listing) => !listing.done && collections.root == Some(&listing.path),
        Folder::Opening { path } => collections.root == Some(path),
        Folder::None | Folder::Failed { .. } | Folder::Alone { .. } => false,
    };
    let line = |name: &str| -> String {
        let mut args = Args::new();
        args.set("name", name);
        match (collections.root, collections.folder) {
            (_, Folder::Alone { .. }) => name.to_owned(),
            (None, _) => words.text("collections-no-folder"),
            (Some(_), _) if reading => words.text_with("folders-reading", Some(&args)),
            // Folder mode's form: what is open is a folder.
            (Some(_), _) => OpenKind::Folder.label(&words, name),
        }
    };
    let whole_name = match collections.folder {
        Folder::Alone { photos, active, .. } => photos
            .get(*active)
            .map(|photo| photo.name.clone())
            .unwrap_or_default(),
        _ => collections.root.map(last_part).unwrap_or_default(),
    };
    let whole = line(&whole_name);
    // The name takes what the rest of the line leaves.
    let measure = |text: &str| {
        let galley = painter.layout_no_wrap(text.to_owned(), font.clone(), egui::Color32::WHITE);
        galley.size().x
    };
    let room = width - measure(&line(""));
    let cut = middle_cut(painter, &whole_name, "", font, room.max(0.0));
    (line(&cut), whole)
}

/// Collections' top line: a box saying what is open, a Boxed choice's look, which lists the
/// recents, newest first, to open one, a missing one marked with Locate… and Remove from
/// the List; then ＋, which makes or opens one, after it in the focus order too.
fn top_line(ui: &mut egui::Ui, collections: &Collections<'_>, actions: &mut Vec<Asked>) {
    let t = theme(ui.ctx());
    let words = translator(ui.ctx());
    let line = vec2(ui.available_width(), t.sizes.panel_line);
    ui.allocate_ui_with_layout(line, Layout::left_to_right(Align::Center), |ui| {
        ui.spacing_mut().item_spacing.x = t.spacing.xs;
        let plus_name = words.text("collections-plus");
        let plus = IconButton::new(Icon::Plus, &plus_name);
        let plus_side = plus.side(ui);
        // Import… after ＋, a default text button, unless it would leave the box under
        // IMPORT_FOLDS_UNDER: then it is ＋'s first item.
        let import_words = words.text("action-import");
        let why_not = words.text("action-import-modal");
        // The Toolbar's dot and words while a card with new photos is in (decision 85).
        let mut import = Button::new(&import_words)
            .height(t.sizes.control)
            .enabled(collections.import)
            .dot(collections.card.is_some());
        if !collections.import {
            import = import.tip(&why_not);
        } else if let Some(card) = collections.card {
            import = import.tip(card);
        }
        let import_width = import.natural_width(ui) + t.spacing.xs;
        let room = ui.available_width() - plus_side - t.spacing.xs;
        let import_shown = room - import_width >= IMPORT_FOLDS_UNDER;
        let width = (room - if import_shown { import_width } else { 0.0 }).max(0.0);
        let ctx = ui.ctx().clone();
        let (_, whole) = open_line(
            &ctx,
            ui.painter(),
            collections,
            &egui::FontId::default(),
            f32::INFINITY,
        );
        let name = words.text("collections-open-name");
        let icon = match collections.folder {
            Folder::Alone { .. } => Icon::Photo,
            _ => Icon::Folder,
        };
        let response =
            ChoiceBox::new(&name, &whole)
                .icon(icon)
                .show(ui, width, |painter, font, room| {
                    open_line(&ctx, painter, collections, font, room).0
                });
        // Its count, which the tree's row shows, said with it.
        if let Some(count) = collections.root.and_then(|root| collections.count(root)) {
            let mut args = Args::new();
            args.set("count", count as f64);
            let count = words.text_with("photo-count", Some(&args));
            ctx.accesskit_node_builder(response.id, |node| node.set_description(count));
        }
        // The paths the list was built from, kept under its id, so that a list that changes
        // while it is open still opens the folder chosen.
        let paths = popup::button_menu(response.id).with("paths");
        let chosen = pull_down(ui, &response, &name, || {
            let (entries, listed) = recents_menu(&ctx, collections);
            ctx.data_mut(|d| d.insert_temp(paths, listed));
            entries
        });
        if let Some(chosen) = chosen {
            let listed: Vec<PathBuf> = ctx.data(|d| d.get_temp(paths)).unwrap_or_default();
            actions.extend(recent_action(&chosen, &listed));
        }
        let plus = plus.show(ui);
        let folded = (!import_shown).then_some(collections.import);
        let chosen = pull_down(ui, &plus, &plus_name, || {
            plus_menu(&ctx, collections.keys, folded, collections.card)
        });
        match chosen.as_deref() {
            Some("open-folder") => actions.push(Asked::OpenFolder),
            Some("open") => actions.push(Asked::OpenFiles),
            Some("import") => actions.push(Asked::Import),
            _ => {}
        }
        if import_shown {
            let response = import.show(ui);
            if let Some(card) = collections.card {
                ctx.accesskit_node_builder(response.id, |node| node.set_description(card));
            }
            if response.clicked() && collections.import {
                actions.push(Asked::Import);
            }
        }
    });
}

/// The least the top line's box keeps before Import… goes into ＋'s menu, in points: at the
/// Tools panel's narrowest, 240, it does.
pub const IMPORT_FOLDS_UNDER: f32 = 140.0;

/// ＋'s menu, in the wireframe's order: Import… first where it is folded into it, `folded`
/// saying whether it can run, its tip a card's words, `card`, while one with new photos is
/// in; New Library…, which comes later, drawn disabled, then the ways to open, with their
/// keys.
fn plus_menu(
    ctx: &egui::Context,
    keys: &Keys,
    folded: Option<bool>,
    card: Option<&str>,
) -> Vec<Entry> {
    let words = translator(ctx);
    let later = words.text("section-tab-later");
    let with_keys = |item: Item, keys: &Option<String>| match keys {
        Some(keys) => item.shortcut(keys.clone()),
        None => item,
    };
    let import = folded.map(|enabled| {
        let item = Item::new("import", words.text("action-import")).enabled(enabled);
        let item = match card {
            _ if !enabled => item.tip(words.text("action-import-modal")),
            Some(card) => item.tip(card),
            None => item,
        };
        [Entry::Item(with_keys(item, &keys.import)), Entry::Separator]
    });
    import
        .into_iter()
        .flatten()
        .chain([
            Entry::Item(
                Item::new("new-library", words.text("action-new-library"))
                    .enabled(false)
                    .tip(later),
            ),
            Entry::Separator,
            Entry::Item(with_keys(
                Item::new("open-folder", words.text("action-open-folder")),
                &keys.folder,
            )),
            Entry::Item(with_keys(
                Item::new("open", words.text("action-open")),
                &keys.files,
            )),
        ])
        .collect()
}

/// The recents' list under the top line's box, with the paths its items stand for: each
/// by its label, "Folder: 2026-10 Lisbon" ([`OpenKind::label`]), the tree's root checked,
/// its path in its tooltip; a missing one marked, as a submenu whose first line says why,
/// disabled, then Try Again where its opening failed this run, Locate… and Remove from the
/// List.
fn recents_menu(ctx: &egui::Context, collections: &Collections<'_>) -> (Vec<Entry>, Vec<PathBuf>) {
    let words = translator(ctx);
    // Open Recent's Clear Menu, its words and its state: with no recent, disabled.
    let clear = Item::new(CLEAR_RECENTS, words.text("action-clear-recent"))
        .enabled(!collections.recent.is_empty());
    if collections.recent.is_empty() {
        let none = Item::new("none", words.text("collections-recents-none")).enabled(false);
        let entries = vec![Entry::Item(none), Entry::Separator, Entry::Item(clear)];
        return (entries, Vec::new());
    }
    let open = collections.root;
    let mut entries: Vec<Entry> = collections
        .recent
        .iter()
        .enumerate()
        .map(|(i, recent)| {
            let label = recent.kind.label(&words, &last_part(recent.path));
            let tip = home_relative(recent.path, collections.home);
            let Some(why) = recent.missing else {
                let item = Item::new(format!("open:{i}"), label).tip(tip);
                return Entry::Item(item.checked(open == Some(recent.path)));
            };
            let mut args = Args::new();
            args.set("label", label.as_str());
            let text = words.text_with("collections-recent-missing", Some(&args));
            let reason = Item::new(format!("why:{i}"), missing_words(&words, why))
                .enabled(false)
                .tip(tip);
            let mut entries = vec![Entry::Item(reason), Entry::Separator];
            if matches!(why, Missing::Failed(_)) {
                let again = Item::new(format!("open:{i}"), words.text("collections-try-again"));
                entries.push(Entry::Item(again));
            }
            entries.push(Entry::Item(Item::new(
                format!("locate:{i}"),
                words.text("collections-locate"),
            )));
            entries.push(Entry::Item(Item::new(
                format!("remove:{i}"),
                words.text("collections-remove"),
            )));
            Entry::Submenu(Submenu::new(format!("missing:{i}"), text, entries))
        })
        .collect();
    entries.extend([Entry::Separator, Entry::Item(clear)]);
    let paths = collections
        .recent
        .iter()
        .map(|r| r.path.to_owned())
        .collect();
    (entries, paths)
}

/// The id of Clear Menu in the recents' list.
const CLEAR_RECENTS: &str = "clear-recent";

/// What the item `id` of the recents' list asks for, of the path it stood for in
/// `listed`, the list as it was built.
fn recent_action(id: &str, listed: &[PathBuf]) -> Option<Asked> {
    if id == CLEAR_RECENTS {
        return Some(Asked::ClearRecents);
    }
    let (what, i) = id.split_once(':')?;
    let path = listed.get(i.parse::<usize>().ok()?)?.clone();
    match what {
        "open" => Some(Asked::Open(path)),
        "locate" => Some(Asked::Locate(path)),
        "remove" => Some(Asked::Remove(path)),
        _ => None,
    }
}

/// Why a recent folder cannot be opened, in words.
pub fn missing_words(words: &Translator, why: Missing<'_>) -> String {
    match why {
        Missing::Failed(reason) => {
            let mut args = Args::new();
            args.set("reason", reason);
            words.text_with("folders-recent-missing", Some(&args))
        }
        Missing::Gone => words.text("folders-recent-gone"),
    }
}

/// One row of the tree: set in by its `level`, from 1; a chevron where it has subfolders
/// shown or hidden; the folder's icon, its name cut in its middle and its photo count at
/// the end where known. The active folder's is chosen, on `list_chosen`. To screen readers a
/// tree item with its level, the root's 0, chosen (selected) and open state, described by
/// its count where known and its path, as its tooltip writes it.
struct TreeRow<'a> {
    level: usize,
    name: &'a str,
    count: Option<usize>,
    /// The folder's path as its tooltip writes it, the home folder as `~`.
    shown: &'a str,
    /// Some for a row whose subfolders show (true) or hide (false) under it.
    expanded: Option<bool>,
    chosen: bool,
}

impl TreeRow<'_> {
    /// Draws it, as every tree row is drawn ([`crate::tree_row::TreeRow`]); returns its
    /// response and whether its chevron was clicked.
    fn show(self, ui: &mut egui::Ui) -> (egui::Response, bool) {
        let t = theme(ui.ctx());
        let (response, chevron) = crate::tree_row::TreeRow {
            id: None,
            level: self.level,
            name: self.name,
            expanded: self.expanded,
            mark: None,
            icon: Some(Icon::Folder),
            count: self
                .count
                .map(|count| crate::tree_row::count(ui.ctx(), count)),
            chosen: self.chosen,
            enabled: true,
            role: egui::Role::TreeItem,
            label: None,
        }
        .show(ui);
        let (chosen, count) = (self.chosen, self.count);
        let words = translator(ui.ctx());
        let description = match count {
            Some(count) => {
                let mut args = Args::new();
                args.set("count", count as f64);
                let count = words.text_with("photo-count", Some(&args));
                format!("{count}, {}", self.shown)
            }
            None => self.shown.to_owned(),
        };
        ui.ctx().accesskit_node_builder(response.id, |node| {
            node.set_selected(chosen);
            node.set_description(description);
        });
        let on_chevron = self.expanded.is_some()
            && response.clicked()
            && response
                .interact_pointer_pos()
                .is_some_and(|at| chevron.expand(t.spacing.xxs).contains(at));
        (response, on_chevron)
    }
}

/// A folder row's right-click menu: Show in Folder, named as the platform's file manager
/// is (Show in Finder on the Mac), and Open, which chooses it as a click does.
fn row_menu(ui: &egui::Ui, response: &egui::Response, name: &str, path: &Path) -> Option<Asked> {
    let words = translator(ui.ctx());
    let mut args = Args::new();
    args.set("name", name);
    let menu = words.text_with("collections-folder-menu", Some(&args));
    let chosen = context_menu(ui, response, &menu, || {
        vec![
            Entry::Item(Item::new(
                "show",
                words.text(reveal::FILE_MANAGER.show_message()),
            )),
            Entry::Item(Item::new("open", words.text("collections-open-row"))),
        ]
    })?;
    match chosen.as_str() {
        "show" => Some(Asked::ShowInFolder(path.to_owned())),
        "open" => Some(Asked::Choose(path.to_owned())),
        _ => None,
    }
}

/// The Folders group's rows: the tree of the folder opened, its root at the top with its
/// photo count and nothing above it, and, while a folder is open, its subfolders a level in,
/// each with its own while open; the active folder chosen. A click chooses a folder, the
/// tree staying as it is, the chevron or ← and → show or hide a folder's subfolders, and a
/// right-click holds Show in Folder and Open. A photo alone has Open This Folder in its place.
fn tree(ui: &mut egui::Ui, collections: &Collections<'_>, actions: &mut Vec<Asked>) {
    let words = translator(ui.ctx());
    // A photo alone has no tree: its folder is offered instead.
    if let Some((_, folder)) = alone(collections.folder) {
        let this = words.text("collections-open-this-folder");
        let shown = home_relative(folder, collections.home);
        let response = open_this_row(ui, &this, &shown).on_hover_text(shown);
        if response.clicked() {
            actions.push(Asked::Open(folder.to_owned()));
        }
        return;
    }
    // With none open, the top line says so, and the tree shows nothing.
    let Some(root) = collections.root else {
        return;
    };
    let folders = words.text("collections-folders");
    let top = Branch {
        path: root,
        name: &last_part(root),
        level: 1,
    };
    ui.scope_builder(
        UiBuilder::new()
            .id_salt("collections tree")
            .accessibility_role(egui::Role::Tree)
            .accessibility_label(&folders),
        |ui| top.show(ui, collections, actions),
    );
}

/// What the library said of a folder's subfolders.
#[derive(Clone, Copy)]
enum Inside<'a> {
    Listed(&'a [String]),
    /// They could not be listed, for this reason.
    Unreadable(&'a str),
}

impl<'a> Inside<'a> {
    fn of(listed: &'a Result<Vec<String>, String>) -> Self {
        match listed {
            Ok(names) => Inside::Listed(names),
            Err(why) => Inside::Unreadable(why),
        }
    }
}

/// A folder in the tree.
struct Branch<'a> {
    path: &'a Path,
    name: &'a str,
    level: usize,
}

impl Branch<'_> {
    /// Its row and, while it is open, its subfolders under it a level in. Until the library
    /// has listed them, a quiet "Reading…", and their ask, which the app sends once an open
    /// ([`Asked::Ask`]), so a folder left open is asked again after the folder is opened
    /// again. Where they could not be listed, the reason and Try Again, its chevron kept: a
    /// share down a moment is not a folder with none. Open or closed as the person left it
    /// this run, else open for the root and closed for the others; a folder listed with no
    /// subfolders has no chevron. Chosen where it is the active folder.
    fn show(self, ui: &mut egui::Ui, collections: &Collections<'_>, actions: &mut Vec<Asked>) {
        let listed = collections.subfolders(self.path);
        let chosen = shown(collections.folder) == Some(self.path);
        let root = collections.root == Some(self.path);
        let open = collections.tree.get(self.path).copied().unwrap_or(root);
        let chevron = match listed {
            Some(Inside::Listed([])) => None,
            _ => Some(open),
        };
        let shown = home_relative(self.path, collections.home);
        let (response, on_chevron) = TreeRow {
            level: self.level,
            name: self.name,
            count: collections.count(self.path),
            shown: &shown,
            expanded: chevron,
            chosen,
        }
        .show(ui);
        let response = response.on_hover_text(shown);
        // ← closes the folder, → opens it, as a tree's keys do.
        let key = |key: egui::Key| {
            response.has_focus() && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
        };
        let (left, right) = (key(egui::Key::ArrowLeft), key(egui::Key::ArrowRight));
        if left || right {
            ui.memory_mut(|m| m.move_focus(egui::FocusDirection::None));
        }
        let toggle = on_chevron || (chevron.is_some() && ((left && open) || (right && !open)));
        if toggle {
            actions.push(Asked::ToggleTree(self.path.to_owned()));
        } else if response.clicked() && !chosen {
            actions.push(Asked::Choose(self.path.to_owned()));
        }
        actions.extend(row_menu(ui, &response, self.name, self.path));
        if chevron != Some(true) {
            return;
        }
        let names = match listed {
            Some(Inside::Listed(names)) => names,
            Some(Inside::Unreadable(why)) => {
                if retry_row(ui, self.level + 1, why) {
                    actions.push(Asked::Retry(self.path.to_owned()));
                }
                return;
            }
            None => {
                reading_row(ui, self.level + 1);
                actions.push(Asked::Ask(self.path.to_owned()));
                return;
            }
        };
        for sub in names {
            let full = self.path.join(sub);
            Branch {
                path: &full,
                name: sub,
                level: self.level + 1,
            }
            .show(ui, collections, actions);
        }
    }
}

/// The line under a folder whose subfolders could not be listed, set in at `level`: "Could
/// not be read. Try Again", a button, the reason in its tooltip. Returns whether it was
/// pressed.
fn retry_row(ui: &mut egui::Ui, level: usize, why: &str) -> bool {
    let t = theme(ui.ctx());
    let size = vec2(ui.available_width(), t.sizes.panel_line);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    // The list is short: a row the keys reach is scrolled into sight.
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let words = translator(ui.ctx()).text("collections-unreadable");
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let band = rect.expand2(vec2(t.spacing.xs, 0.0));
        if response.hovered() {
            painter.rect_filled(band, t.shape.radius, t.colors.hover);
        }
        let indent = (level.saturating_sub(1)) as f32 * LEVEL_INDENT;
        let x = rect.left() + indent + Icon::ChevronEnd.size() + t.spacing.xs;
        let font = egui::FontId::proportional(t.text.small);
        let galley = painter.layout_no_wrap(words.clone(), font, t.colors.text_secondary);
        let at = pos2(x, rect.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, t.colors.text_secondary);
        if response.has_focus() {
            focus_ring_centred(painter, band, &t);
        }
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, &words));
    response.on_hover_text(why).clicked()
}

/// The quiet line under a folder whose subfolders the library is listing, set in at
/// `level`.
fn reading_row(ui: &mut egui::Ui, level: usize) {
    let t = theme(ui.ctx());
    let size = vec2(ui.available_width(), t.sizes.panel_line);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let words = translator(ui.ctx()).text("collections-reading");
    if ui.is_rect_visible(rect) {
        let indent = (level.saturating_sub(1)) as f32 * LEVEL_INDENT;
        let x = rect.left() + indent + Icon::ChevronEnd.size() + t.spacing.xs;
        let font = egui::FontId::proportional(t.text.small);
        let painter = ui.painter();
        let galley = painter.layout_no_wrap(words.clone(), font, t.colors.text_secondary);
        let at = pos2(x, rect.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, t.colors.text_secondary);
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &words));
}

/// Open This Folder, a photo alone's one row in Folders, as the wireframe draws it: the
/// folder icon in `text_secondary` and the words in the text colour, underlined, a button
/// for screen readers described by the folder's path, `shown` as its tooltip writes it.
fn open_this_row(ui: &mut egui::Ui, words: &str, shown: &str) -> egui::Response {
    let t = theme(ui.ctx());
    let size = vec2(ui.available_width(), t.sizes.panel_line);
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    // The list is short: a row the keys reach is scrolled into sight.
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    if ui.is_rect_visible(rect) {
        let painter = ui.painter();
        let band = rect.expand2(vec2(t.spacing.xs, 0.0));
        if response.hovered() {
            painter.rect_filled(band, t.shape.radius, t.colors.hover);
        }
        let icon = Rect::from_min_size(
            pos2(rect.left(), rect.center().y - ROW_ICON / 2.0),
            vec2(ROW_ICON, ROW_ICON),
        );
        Icon::Folder.paint(painter, icon, t.colors.text_secondary);
        let x = icon.right() + t.spacing.s;
        let font = egui::FontId::proportional(t.text.body);
        let shown = middle_cut(painter, words, "", &font, (rect.right() - x).max(0.0));
        let format = egui::TextFormat {
            font_id: font,
            color: t.colors.text,
            underline: egui::Stroke::new(1.0, t.colors.text),
            ..Default::default()
        };
        let galley = painter.layout_job(egui::text::LayoutJob::single_section(shown, format));
        painter.galley(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            galley,
            t.colors.text,
        );
        if response.has_focus() {
            focus_ring_centred(painter, band, &t);
        }
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, words));
    let shown = shown.to_owned();
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_description(shown));
    response
}

/// The Viewer's empty state in the middle of `slot`: with nothing open "No folder open",
/// the fallback for the moments the start window waits ([`Empty::Start`]), and "No photo
/// selected" in an open folder, with raws or none, the Browser saying which, each one line
/// alone on the surround, in its text colour, the ways in being File's, Collections' and
/// the keys'; else a card with the heading, and under a folder that failed the two ways to
/// open with their keys.
pub fn empty_state(ui: &mut egui::Ui, slot: Rect, what: Empty<'_>, keys: &Keys) -> Vec<Asked> {
    let t = theme(ui.ctx());
    let words = translator(ui.ctx());
    let ctx = ui.ctx().clone();
    let heading = match what {
        Empty::Start => words.text("collections-no-folder"),
        Empty::Reading(path) => with_folder(&ctx, "folder-reading", &last_part(path)),
        Empty::Failed(path, reason) => {
            let shown = path.display().to_string();
            match reason {
                Some(reason) => {
                    let mut args = Args::new();
                    args.set("folder", shown.as_str());
                    args.set("reason", reason);
                    words.text_with("folder-failed", Some(&args))
                }
                None => with_folder(&ctx, "folder-cancelled", &shown),
            }
        }
        Empty::NoRaws { .. } | Empty::NoneChosen => words.text("folder-no-photo"),
    };
    let buttons = matches!(what, Empty::Failed(..));
    // A line alone where nothing is open or chosen yet; the card where there is more to say
    // or do.
    let boxed = !matches!(
        what,
        Empty::Start | Empty::NoRaws { .. } | Empty::NoneChosen
    );

    let width = (slot.width() - 2.0 * t.spacing.xl).clamp(0.0, 420.0);
    let margin = t.spacing.l;
    // The card's height from its parts, so it can be centred without a layout pass.
    let mut height = 2.0 * margin + t.text.heading * 1.6;
    if buttons {
        height += t.spacing.l + 2.0 * (t.sizes.control + t.spacing.s);
    }
    let height = height.min(slot.height() - 2.0 * t.spacing.m).max(0.0);
    let card = Rect::from_center_size(slot.center(), vec2(width, height));
    let mut actions = Vec::new();
    ui.scope_builder(
        UiBuilder::new()
            .max_rect(card)
            .layout(Layout::top_down(Align::Center)),
        |ui| {
            if boxed {
                ui.painter()
                    .rect_filled(card, t.shape.radius, t.colors.raised);
            }
            ui.add_space(margin);
            ui.spacing_mut().item_spacing.y = t.spacing.s;
            ui.set_width(width);
            ui.add(
                egui::Label::new(egui::RichText::new(&heading).size(t.text.heading).color(
                    if boxed {
                        t.colors.text
                    } else {
                        t.colors.text_on_surround()
                    },
                ))
                .wrap(),
            );
            if buttons {
                ui.add_space(t.spacing.s);
                for (id, keys, action) in [
                    ("action-open-folder", &keys.folder, Asked::OpenFolder),
                    ("action-open", &keys.files, Asked::OpenFiles),
                ] {
                    let words = tr(ui.ctx(), id);
                    let why = if !crate::actions::CHOOSERS {
                        Some(crate::actions::NO_CHOOSERS)
                    } else if !crate::actions::files() {
                        Some(crate::actions::NO_FILES)
                    } else {
                        None
                    };
                    let why = why.map(|why| tr(ui.ctx(), why));
                    let mut button = Button::new(&words).width(width - 2.0 * margin);
                    if let Some(why) = &why {
                        button = button.enabled(false).tip(why);
                    }
                    if let Some(keys) = keys {
                        button = button.keys(keys);
                    }
                    if button.show(ui).clicked() {
                        actions.push(action);
                    }
                }
            }
        },
    );
    actions
}

#[cfg(test)]
mod tests;
