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
//! person asked for as [`Action`]s, which the app carries out.

use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};

use apertrust_tools::Widget;
use apertrust_tools::utility::UtilityDefinition;
use apertrust_ui::components::{
    Button, ChoiceBox, CollapsibleGroup, IconButton, context_menu, focus_ring_centred, middle_cut,
    pull_down, section_list,
};
use apertrust_ui::i18n::Args;
use apertrust_ui::popup::{self, Entry, Item, Submenu};
use apertrust_ui::{Icon, theme, tr, translator};
use eframe::egui::{self, Align, Layout, Rect, Sense, UiBuilder, pos2, vec2};

use crate::folder::Folder;
use crate::recents::OpenKind;
use crate::tools::{Head, Pressed};
use crate::utility::{Context, UtilityTool};
use crate::{export, reveal};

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
pub enum Action {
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

/// A folder's last part, or the whole path where it has none.
fn name(path: &Path) -> String {
    path.file_name().map_or_else(
        || path.display().to_string(),
        |name| name.to_string_lossy().into_owned(),
    )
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
    type Action = Action;

    fn definition(&self) -> &'static UtilityDefinition {
        declared()
    }

    fn body(&mut self, widget: Widget, ui: &mut egui::Ui, cx: &mut Context<'_>) -> Vec<Action> {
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
                        actions.push(Action::ToggleFolders);
                    }
                });
            }
            _ => {}
        }
        actions
    }
}

/// What Collections' header is given (decision 93): open as `collections.open` says, ⋯
/// holding its own items ([`options`]), which act on no photo, and no peek, since it edits
/// nothing of the photo's.
pub fn head(ui: &egui::Ui, collections: &Collections<'_>) -> Head {
    Head {
        open: collections.open.collections,
        options: options(ui, collections),
        enabled: true,
        ..Head::default()
    }
}

/// Collections' own items in its ⋯, not yet declared as registry actions (decision 93
/// leaves them open): Show in Finder, which shows the root, what the top line names, or the
/// active photo alone in its folder; for photos alone Open This Folder before it.
fn options(ui: &egui::Ui, collections: &Collections<'_>) -> Vec<Entry> {
    let words = translator(ui.ctx());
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
pub fn pressed(collections: &Collections<'_>, pressed: &Pressed) -> Option<Action> {
    let alone = alone(collections.folder);
    match (pressed, collections.root, alone) {
        (Pressed::Toggle, _, _) => Some(Action::Toggle),
        (Pressed::Own(id), Some(root), _) if id == REVEAL => Some(Action::Reveal(root.to_owned())),
        (Pressed::Own(id), None, Some((photo, _))) if id == REVEAL => {
            Some(Action::ShowInFolder(photo.to_owned()))
        }
        (Pressed::Own(id), _, Some((_, folder))) if id == OPEN_THIS_FOLDER => {
            Some(Action::Open(folder.to_owned()))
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
        _ => collections.root.map(name).unwrap_or_default(),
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
fn top_line(ui: &mut egui::Ui, collections: &Collections<'_>, actions: &mut Vec<Action>) {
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
            Some("open-folder") => actions.push(Action::OpenFolder),
            Some("open") => actions.push(Action::OpenFiles),
            Some("import") => actions.push(Action::Import),
            _ => {}
        }
        if import_shown {
            let response = import.show(ui);
            if let Some(card) = collections.card {
                ctx.accesskit_node_builder(response.id, |node| node.set_description(card));
            }
            if response.clicked() && collections.import {
                actions.push(Action::Import);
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
            let label = recent.kind.label(&words, &name(recent.path));
            let tip = export::shown(recent.path, collections.home);
            let Some(why) = recent.missing else {
                let item = Item::new(format!("open:{i}"), label).tip(tip);
                return Entry::Item(item.checked(open == Some(recent.path)));
            };
            let mut args = Args::new();
            args.set("label", label.as_str());
            let text = words.text_with("collections-recent-missing", Some(&args));
            let reason = Item::new(format!("why:{i}"), missing_words(ctx, why))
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
fn recent_action(id: &str, listed: &[PathBuf]) -> Option<Action> {
    if id == CLEAR_RECENTS {
        return Some(Action::ClearRecents);
    }
    let (what, i) = id.split_once(':')?;
    let path = listed.get(i.parse::<usize>().ok()?)?.clone();
    match what {
        "open" => Some(Action::Open(path)),
        "locate" => Some(Action::Locate(path)),
        "remove" => Some(Action::Remove(path)),
        _ => None,
    }
}

/// Why a recent folder cannot be opened, in words.
pub fn missing_words(ctx: &egui::Context, why: Missing<'_>) -> String {
    let words = translator(ctx);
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
fn row_menu(ui: &egui::Ui, response: &egui::Response, name: &str, path: &Path) -> Option<Action> {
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
        "show" => Some(Action::ShowInFolder(path.to_owned())),
        "open" => Some(Action::Choose(path.to_owned())),
        _ => None,
    }
}

/// The Folders group's rows: the tree of the folder opened, its root at the top with its
/// photo count and nothing above it, and, while a folder is open, its subfolders a level in,
/// each with its own while open; the active folder chosen. A click chooses a folder, the
/// tree staying as it is, the chevron or ← and → show or hide a folder's subfolders, and a
/// right-click holds Show in Folder and Open. A photo alone has Open This Folder in its place.
fn tree(ui: &mut egui::Ui, collections: &Collections<'_>, actions: &mut Vec<Action>) {
    let words = translator(ui.ctx());
    // A photo alone has no tree: its folder is offered instead.
    if let Some((_, folder)) = alone(collections.folder) {
        let this = words.text("collections-open-this-folder");
        let shown = export::shown(folder, collections.home);
        let response = open_this_row(ui, &this, &shown).on_hover_text(shown);
        if response.clicked() {
            actions.push(Action::Open(folder.to_owned()));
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
        name: &name(root),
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
    /// ([`Action::Ask`]), so a folder left open is asked again after the folder is opened
    /// again. Where they could not be listed, the reason and Try Again, its chevron kept: a
    /// share down a moment is not a folder with none. Open or closed as the person left it
    /// this run, else open for the root and closed for the others; a folder listed with no
    /// subfolders has no chevron. Chosen where it is the active folder.
    fn show(self, ui: &mut egui::Ui, collections: &Collections<'_>, actions: &mut Vec<Action>) {
        let listed = collections.subfolders(self.path);
        let chosen = shown(collections.folder) == Some(self.path);
        let root = collections.root == Some(self.path);
        let open = collections.tree.get(self.path).copied().unwrap_or(root);
        let chevron = match listed {
            Some(Inside::Listed([])) => None,
            _ => Some(open),
        };
        let shown = export::shown(self.path, collections.home);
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
            actions.push(Action::ToggleTree(self.path.to_owned()));
        } else if response.clicked() && !chosen {
            actions.push(Action::Choose(self.path.to_owned()));
        }
        actions.extend(row_menu(ui, &response, self.name, self.path));
        if chevron != Some(true) {
            return;
        }
        let names = match listed {
            Some(Inside::Listed(names)) => names,
            Some(Inside::Unreadable(why)) => {
                if retry_row(ui, self.level + 1, why) {
                    actions.push(Action::Retry(self.path.to_owned()));
                }
                return;
            }
            None => {
                reading_row(ui, self.level + 1);
                actions.push(Action::Ask(self.path.to_owned()));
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
pub fn empty_state(ui: &mut egui::Ui, slot: Rect, what: Empty<'_>, keys: &Keys) -> Vec<Action> {
    let t = theme(ui.ctx());
    let words = translator(ui.ctx());
    let ctx = ui.ctx().clone();
    let heading = match what {
        Empty::Start => words.text("collections-no-folder"),
        Empty::Reading(path) => with_folder(&ctx, "folder-reading", &name(path)),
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
                    ("action-open-folder", &keys.folder, Action::OpenFolder),
                    ("action-open", &keys.files, Action::OpenFiles),
                ] {
                    let words = tr(ui.ctx(), id);
                    let mut button = Button::new(&words).width(width - 2.0 * margin);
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
mod tests {
    use super::*;

    /// Collections drawn as the Photos tab draws it (`photos_tool`): its header every
    /// tool's, with its own ⋯ items, its page through its `UtilityTool`. Returns what it
    /// asked for.
    fn drawn(ui: &mut egui::Ui, collections: &mut Collections<'_>) -> Vec<Action> {
        let (mirror, settings) = (crate::mirror::tests::mirror(), Settings::default());
        let (words, mut commands) = (translator(ui.ctx()), Vec::new());
        let mut cx = Context {
            mirror: Some(&mirror),
            settings: &settings,
            words: &words,
            commands: &mut commands,
        };
        let head = head(ui, collections);
        let section = crate::utility::section(ui, collections, &mut cx, head, false);
        let mut actions: Vec<Action> = (section.pressed.iter())
            .filter_map(|asked| pressed(collections, asked))
            .collect();
        actions.extend(section.actions);
        actions
    }
    use crate::folder::Listing;

    fn listing(photos: usize, done: bool) -> Folder {
        let photo = |i: usize| apertrust_engine::session::library::Photo {
            name: format!("IMG_{i}.ARW"),
            size: 1,
            modified: None,
            edit: apertrust_engine::session::library::EditState::None,
            rating: Default::default(),
            fields: Default::default(),
        };
        Folder::Open(Listing {
            name: "Wedding".to_owned(),
            path: PathBuf::from("/photos/Wedding"),
            subfolders: Vec::new(),
            photos: (0..photos).map(photo).collect(),
            done,
            taken: None,
            thumbnails: Default::default(),
        })
    }

    #[test]
    fn the_empty_state_follows_the_folder() {
        assert_eq!(Empty::of(&Folder::None), Empty::Start);
        let reading = Folder::Opening {
            path: PathBuf::from("/photos/a"),
        };
        assert_eq!(Empty::of(&reading), Empty::Reading(Path::new("/photos/a")));
        let failed = Folder::Failed {
            path: PathBuf::from("/photos/a"),
            reason: Some("gone".to_owned()),
        };
        assert_eq!(
            Empty::of(&failed),
            Empty::Failed(Path::new("/photos/a"), Some("gone"))
        );
        // Listed but for a chunk: still reading; then none, or some.
        assert!(matches!(Empty::of(&listing(0, false)), Empty::Reading(_)));
        assert_eq!(
            Empty::of(&listing(0, true)),
            Empty::NoRaws { subfolders: false }
        );
        let Folder::Open(mut parent) = listing(0, true) else {
            unreachable!()
        };
        parent.subfolders = vec!["Day 1".to_owned()];
        assert_eq!(
            Empty::of(&Folder::Open(parent)),
            Empty::NoRaws { subfolders: true }
        );
        assert_eq!(Empty::of(&listing(3, true)), Empty::NoneChosen);
    }

    use crate::settings::Settings;
    use apertrust_ui::components::{PanelBody, Section};
    use apertrust_ui::{Builtin, Locale, Theme};
    use egui::accesskit::Role;
    use egui_kittest::Harness;
    use egui_kittest::kittest::{NodeT as _, Queryable as _};

    /// An open folder with subfolders and every photo listed.
    fn wedding() -> Folder {
        let Folder::Open(mut listing) = listing(120, true) else {
            unreachable!()
        };
        listing.subfolders = vec!["Edits".to_owned(), "Selects".to_owned()];
        Folder::Open(listing)
    }

    /// Two recent folders, the second one that could not be opened.
    fn recent() -> Vec<Recent<'static>> {
        vec![
            Recent {
                kind: OpenKind::Folder,
                path: Path::new("/photos/Portraits"),
                missing: None,
            },
            Recent {
                kind: OpenKind::Folder,
                path: Path::new("/photos/Gone"),
                missing: Some(Missing::Failed("the folder is missing")),
            },
        ]
    }

    fn sized(
        size: egui::Vec2,
        draw: impl Fn(&mut egui::Ui, &mut Vec<Action>) + 'static,
    ) -> Harness<'static, Vec<Action>> {
        themed(Theme::default(), size, draw)
    }

    fn themed(
        theme: Theme,
        size: egui::Vec2,
        draw: impl Fn(&mut egui::Ui, &mut Vec<Action>) + 'static,
    ) -> Harness<'static, Vec<Action>> {
        Harness::builder()
            .with_size(size)
            .with_context_setup(move |ctx| {
                apertrust_ui::install(ctx, theme.clone());
                apertrust_ui::set_locale(ctx, Locale::EnGb);
            })
            .build_ui_state(
                move |ui, actions: &mut Vec<Action>| draw(ui, actions),
                Vec::new(),
            )
    }

    /// Collections and its Folders, both open.
    const OPEN_ALL: Open = Open {
        collections: true,
        folders: true,
    };

    /// The keys of the two ways to open, as a Linux keymap writes them.
    fn keys() -> Keys {
        Keys {
            folder: Some("Ctrl+Shift+O".to_owned()),
            files: Some("Ctrl+O".to_owned()),
            import: Some("Ctrl+I".to_owned()),
        }
    }

    /// Collections drawn from `folder` and `recent`, its parts open as `open` says, the
    /// open folder's subfolders shown while `tree`.
    fn collections_drawn(
        size: egui::Vec2,
        folder: impl Fn() -> Folder + 'static,
        recent: impl Fn() -> Vec<Recent<'static>> + 'static,
        open: Open,
        tree: bool,
    ) -> Harness<'static, Vec<Action>> {
        sized(size, move |ui, actions| {
            let (folder, recent, keys) = (folder(), recent(), keys());
            // The open folder closed where `tree` is false.
            let mut kept = BTreeMap::new();
            if let Some(path) = shown(&folder).filter(|_| !tree) {
                kept.insert(path.to_owned(), false);
            }
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &HashMap::new(),
                recent: &recent,
                open,
                tree: &kept,
                inside: &HashMap::new(),
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        })
    }

    fn wedding_collections() -> Harness<'static, Vec<Action>> {
        collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, OPEN_ALL, true)
    }

    /// The tree: the folder opened at its top, chosen, its subfolders a level in, each with
    /// its level, the root's open state and its count, for screen readers; a click on a
    /// subfolder chooses it.
    #[test]
    fn the_tree_holds_the_open_folder_and_its_subfolders_a_level_in() {
        let mut harness = wedding_collections();
        harness.run();
        harness.get_by_role_and_label(Role::Tree, "Folders");
        let open = harness.get_by_role_and_label(Role::TreeItem, "Wedding");
        let node = open.accesskit_node();
        assert_eq!(node.data().level(), Some(0));
        assert_eq!(node.data().is_expanded(), Some(true));
        assert_eq!(node.data().is_selected(), Some(true));
        assert_eq!(
            node.data().description(),
            Some("120 photos, /photos/Wedding")
        );
        for sub in ["Edits", "Selects"] {
            let row = harness.get_by_role_and_label(Role::TreeItem, sub);
            assert_eq!(row.accesskit_node().data().level(), Some(1), "{sub}");
            let path = format!("/photos/Wedding/{sub}");
            assert_eq!(row.accesskit_node().data().description(), Some(&*path));
        }
        harness
            .get_by_role_and_label(Role::TreeItem, "Edits")
            .click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [Action::Choose(PathBuf::from("/photos/Wedding/Edits"))]
        );
        // → and ← on the open folder show and hide its subfolders.
        harness
            .get_by_role_and_label(Role::TreeItem, "Wedding")
            .focus();
        harness.run();
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        assert_eq!(
            harness.state().last(),
            Some(&Action::ToggleTree(PathBuf::from("/photos/Wedding")))
        );
    }

    /// Each folder the tree's walk has counted has its count, for screen readers as on its
    /// row; one not reached yet has none.
    #[test]
    fn a_walked_folder_has_its_count_and_one_not_reached_none() {
        let mut harness = sized(egui::vec2(320.0, 700.0), |ui, actions| {
            let (folder, recent, keys) = (wedding(), recent(), keys());
            let counts = HashMap::from([(PathBuf::from("/photos/Wedding/Edits"), 7)]);
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &counts,
                recent: &recent,
                open: OPEN_ALL,
                tree: &BTreeMap::new(),
                inside: &HashMap::new(),
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        });
        harness.run();
        let description = |name: &str| {
            let row = harness.get_by_role_and_label(Role::TreeItem, name);
            row.accesskit_node().data().description().map(str::to_owned)
        };
        assert_eq!(
            description("Edits").as_deref(),
            Some("7 photos, /photos/Wedding/Edits")
        );
        assert_eq!(
            description("Selects").as_deref(),
            Some("/photos/Wedding/Selects")
        );
    }

    /// A subfolder opens a level of its own: its subfolders once listed, a quiet line
    /// while they are read, and no chevron where it has none.
    #[test]
    fn a_subfolder_opens_a_level_of_its_own() {
        let listed = || {
            let Folder::Open(mut listing) = wedding() else {
                unreachable!()
            };
            listing.subfolders.push("Raw".to_owned());
            Folder::Open(listing)
        };
        let listed_inside = || {
            let inside = [("Edits", vec!["Picks".to_owned()]), ("Raw", Vec::new())];
            let wedding = Path::new("/photos/Wedding");
            HashMap::from(inside.map(|(folder, names)| (wedding.join(folder), Ok(names))))
        };
        let opened = || {
            let tree = [("Edits", true), ("Selects", true)]
                .map(|(folder, open)| (PathBuf::from("/photos/Wedding").join(folder), open));
            BTreeMap::from(tree)
        };
        let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
            let (folder, keys, tree, inside) = (listed(), keys(), opened(), listed_inside());
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &HashMap::new(),
                recent: &[],
                open: OPEN_ALL,
                tree: &tree,
                inside: &inside,
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        });
        harness.run();
        let picks = harness.get_by_role_and_label(Role::TreeItem, "Picks");
        assert_eq!(picks.accesskit_node().data().level(), Some(2));
        let edits = harness.get_by_role_and_label(Role::TreeItem, "Edits");
        assert_eq!(edits.accesskit_node().data().is_expanded(), Some(true));
        // Selects is open but not listed yet; Raw was listed with none.
        harness.get_by_label("Reading…");
        let raw = harness.get_by_role_and_label(Role::TreeItem, "Raw");
        assert_eq!(raw.accesskit_node().data().is_expanded(), None);
        // → on a closed subfolder opens it, ← on an open one closes it.
        harness
            .get_by_role_and_label(Role::TreeItem, "Edits")
            .focus();
        harness.run();
        harness.key_press(egui::Key::ArrowLeft);
        harness.run();
        // Selects, open and not listed, asks for its subfolders each frame it is drawn.
        let selects = PathBuf::from("/photos/Wedding/Selects");
        let (asks, rest): (Vec<_>, Vec<_>) = harness
            .state()
            .iter()
            .cloned()
            .partition(|action| matches!(action, Action::Ask(_)));
        assert!(
            asks.iter().all(|ask| *ask == Action::Ask(selects.clone())),
            "{asks:?}"
        );
        assert!(!asks.is_empty());
        assert_eq!(
            rest,
            [Action::ToggleTree(PathBuf::from("/photos/Wedding/Edits"))]
        );
    }

    /// A folder left open asks for its subfolders while they are not listed, as after the
    /// folder is opened again; its own open subfolder asks once it is listed itself.
    #[test]
    fn an_open_folder_not_listed_asks_and_its_open_subfolder_asks_after_it() {
        let edits = PathBuf::from("/photos/Wedding/Edits");
        let picks = edits.join("Picks");
        let tree = BTreeMap::from([(edits.clone(), true), (picks.clone(), true)]);
        let asked = |inside: HashMap<PathBuf, Result<Vec<String>, String>>| {
            let tree = tree.clone();
            let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
                let (folder, keys) = (wedding(), keys());
                let mut collections = Collections {
                    folder: &folder,
                    root: shown(&folder),
                    counts: &HashMap::new(),
                    recent: &[],
                    open: OPEN_ALL,
                    tree: &tree,
                    inside: &inside,
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
            });
            harness.run();
            let mut asks: Vec<Action> = harness.state().clone();
            asks.dedup();
            asks
        };
        // Opened again, nothing is listed: Edits asks, and Picks waits for it.
        assert_eq!(asked(HashMap::new()), [Action::Ask(edits.clone())]);
        let listed = HashMap::from([(edits.clone(), Ok(vec!["Picks".to_owned()]))]);
        assert_eq!(asked(listed), [Action::Ask(picks)]);
    }

    /// A folder whose subfolders could not be listed keeps its chevron and offers to try
    /// again, its reason in the tooltip.
    #[test]
    fn a_folder_that_could_not_be_listed_offers_to_try_again() {
        let edits = PathBuf::from("/photos/Wedding/Edits");
        let tree = BTreeMap::from([(edits.clone(), true)]);
        let inside = HashMap::from([(edits.clone(), Err("the share is down".to_owned()))]);
        let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
            let (folder, keys) = (wedding(), keys());
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &HashMap::new(),
                recent: &[],
                open: OPEN_ALL,
                tree: &tree,
                inside: &inside,
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        });
        harness.run();
        let row = harness.get_by_role_and_label(Role::TreeItem, "Edits");
        assert_eq!(row.accesskit_node().data().is_expanded(), Some(true));
        harness
            .get_by_role_and_label(Role::Button, "Could not be read. Try Again")
            .click();
        harness.run();
        assert_eq!(*harness.state(), [Action::Retry(edits)]);
    }

    /// Hidden, the subfolders leave the tree, and the open folder says it is closed.
    #[test]
    fn the_open_folder_s_subfolders_hide() {
        let mut harness =
            collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, OPEN_ALL, false);
        harness.run();
        let open = harness.get_by_role_and_label(Role::TreeItem, "Wedding");
        assert_eq!(open.accesskit_node().data().is_expanded(), Some(false));
        assert!(harness.query_by_label("Edits").is_none());
    }

    /// The folder opened is the tree's root, with nothing above it: no way up to its parent.
    #[test]
    fn nothing_is_above_the_root() {
        let mut harness = wedding_collections();
        harness.run();
        assert!(harness.query_by_label_contains("Up to").is_none());
        assert!(harness.query_by_label("photos").is_none());
        let rows: Vec<String> = harness
            .get_all_by_role(Role::TreeItem)
            .filter_map(|row| row.accesskit_node().label())
            .collect();
        assert_eq!(rows, ["Wedding", "Edits", "Selects"]);
    }

    /// Collections ends right after a short tree's last row and stops growing at two thirds
    /// of the Tools panel's body, its header included, a longer tree scrolling under the
    /// top line, which stays where it is; the top line has a tool's margins.
    #[test]
    fn collections_grows_with_its_tree_up_to_its_cap_and_keeps_its_top_line_as_it_scrolls() {
        let with = |subfolders: usize| {
            move || {
                let Folder::Open(mut listing) = listing(120, true) else {
                    unreachable!()
                };
                listing.subfolders = (0..subfolders).map(|i| format!("Day {i}")).collect();
                Folder::Open(listing)
            }
        };
        // Collections, then a line after it, to find where it ends; the panel's height and
        // top, where Collections starts.
        let panel = std::rc::Rc::new(std::cell::Cell::new((0.0, 0.0)));
        let drawn = |subfolders: usize| {
            let folder = with(subfolders);
            let panel = std::rc::Rc::clone(&panel);
            sized(egui::vec2(320.0, 1200.0), move |ui, actions| {
                panel.set((ui.available_height(), ui.cursor().top()));
                let (folder, recent, keys) = (folder(), recent(), keys());
                let mut collections = Collections {
                    folder: &folder,
                    root: shown(&folder),
                    counts: &HashMap::new(),
                    recent: &recent,
                    open: OPEN_ALL,
                    tree: &BTreeMap::new(),
                    inside: &HashMap::new(),
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                PanelBody::new().show(ui, |ui| {
                    actions.extend(drawn(ui, &mut collections));
                    ui.label("After Collections");
                });
            })
        };
        let mut short = drawn(2);
        short.run();
        let mut long = drawn(60);
        long.run();
        let end =
            |harness: &Harness<'_, Vec<Action>>| harness.get_by_label("After Collections").rect();
        let row = |harness: &Harness<'_, Vec<Action>>, name: &str| {
            harness.get_by_role_and_label(Role::TreeItem, name).rect()
        };
        // A short tree: its last row, then only the body's bottom margin and its hairline.
        let t = theme(&long.ctx);
        let under = end(&short).top() - row(&short, "Day 1").bottom();
        assert!(under < 2.0 * t.spacing.l, "{under}");
        // The top line's box, centred in its one-line row, starts where a tool's first
        // row starts, under its header and in from the panel's start.
        let mut tool = Harness::builder()
            .with_size(egui::vec2(320.0, 200.0))
            .with_context_setup(|ctx| apertrust_ui::install(ctx, Theme::default()))
            .build_ui_state(
                |ui, first: &mut egui::Pos2| {
                    PanelBody::new().show(ui, |ui| {
                        Section::new("Exposure", true)
                            .edits()
                            .show(ui, |ui| *first = ui.cursor().min);
                    });
                },
                egui::Pos2::ZERO,
            );
        tool.run();
        let first = *tool.state();
        let line = t.sizes.panel_line;
        let top_line = long.get_by_label("What is open").rect();
        assert_eq!(top_line.left(), first.x);
        assert_eq!(top_line.center().y, first.y + line / 2.0);
        // A long tree: Collections, from its header to its hairline, two thirds of the
        // panel's body high, the line after it following by the item spacing.
        let (height, top) = panel.get();
        let (tall, two_thirds) = (end(&long).top() - top, height * 2.0 / 3.0);
        assert!(
            tall >= two_thirds - 0.5 && tall < two_thirds + t.spacing.l,
            "{tall} {two_thirds}"
        );
        // The groups scroll, the last row out of sight below Collections until then; the
        // top line does not.
        let root = row(&long, "Wedding");
        let before = end(&long).top();
        assert!(row(&long, "Day 59").top() > before);
        long.hover_at(root.center());
        long.event(egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: egui::vec2(0.0, -4000.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: egui::Modifiers::NONE,
        });
        long.run_steps(60);
        assert!(row(&long, "Day 59").bottom() < end(&long).top());
        assert!(row(&long, "Wedding").top() < root.top());
        assert_eq!(long.get_by_label("What is open").rect(), top_line);
        assert_eq!(end(&long).top(), before);
        // A row that takes the focus out of sight is scrolled back into it.
        assert!(row(&long, "Wedding").bottom() < top_line.bottom());
        long.get_by_role_and_label(Role::TreeItem, "Wedding")
            .focus();
        long.run_steps(60);
        let back = row(&long, "Wedding");
        assert!(back.top() >= top_line.bottom(), "{back:?}");
        assert!(back.bottom() <= end(&long).top(), "{back:?}");
    }

    /// With a subfolder chosen, the root stays at the tree's top and in the top line, with
    /// its count and checked among the recents; the chosen folder is selected, with its own
    /// count, and a click on the root or a sibling chooses that one.
    #[test]
    fn a_chosen_subfolder_leaves_the_root_at_the_top() {
        let portraits = Path::new("/photos/Portraits");
        let edits = portraits.join("Edits");
        let chosen = {
            let edits = edits.clone();
            move || {
                let Folder::Open(mut listing) = listing(7, true) else {
                    unreachable!()
                };
                listing.name = "Edits".to_owned();
                listing.path = edits.clone();
                listing.subfolders = vec!["Picks".to_owned()];
                Folder::Open(listing)
            }
        };
        let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
            let (folder, keys, recent) = (chosen(), keys(), recent());
            let names = vec!["Edits".to_owned(), "Selects".to_owned()];
            let inside = HashMap::from([(portraits.to_owned(), Ok(names))]);
            let mut collections = Collections {
                folder: &folder,
                root: Some(portraits),
                counts: &HashMap::from([(portraits.to_owned(), 120)]),
                recent: &recent,
                open: OPEN_ALL,
                tree: &BTreeMap::new(),
                inside: &inside,
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        });
        harness.run();
        let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
        assert_eq!(
            what.accesskit_node().value().as_deref(),
            Some("Folder: Portraits")
        );
        assert_eq!(
            what.accesskit_node().data().description(),
            Some("120 photos")
        );
        let root = harness.get_by_role_and_label(Role::TreeItem, "Portraits");
        let node = root.accesskit_node();
        assert_eq!(node.data().level(), Some(0));
        assert_eq!(node.data().is_selected(), Some(false));
        assert_eq!(node.data().is_expanded(), Some(true));
        assert_eq!(
            node.data().description(),
            Some("120 photos, /photos/Portraits")
        );
        let active = harness.get_by_role_and_label(Role::TreeItem, "Edits");
        let node = active.accesskit_node();
        assert_eq!(node.data().level(), Some(1));
        assert_eq!(node.data().is_selected(), Some(true));
        assert_eq!(
            node.data().description(),
            Some("7 photos, /photos/Portraits/Edits")
        );
        // A sibling has no count, only its path.
        let sibling = harness.get_by_role_and_label(Role::TreeItem, "Selects");
        let said = sibling
            .accesskit_node()
            .data()
            .description()
            .map(str::to_owned);
        assert_eq!(said.as_deref(), Some("/photos/Portraits/Selects"));
        // The root among the recents is the one checked.
        harness
            .get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        harness.run();
        let toggled: Vec<_> = harness
            .get_all_by_label("Folder: Portraits")
            .filter_map(|node| node.accesskit_node().data().toggled())
            .collect();
        assert_eq!(toggled, [egui::accesskit::Toggled::True]);
        harness.key_press(egui::Key::Escape);
        harness.run();
        harness.state_mut().clear();
        harness
            .get_by_role_and_label(Role::TreeItem, "Portraits")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::TreeItem, "Selects")
            .click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [
                Action::Choose(portraits.to_owned()),
                Action::Choose(portraits.join("Selects")),
            ]
        );
        // ⋯'s Show in Finder shows the root, which the top line names.
        harness.state_mut().clear();
        harness
            .get_by_role_and_label(Role::Button, "Collections options")
            .click();
        harness.run();
        let show = translator(&harness.ctx).text(reveal::FILE_MANAGER.show_message());
        harness.get_by_role_and_label(Role::MenuItem, &show).click();
        harness.run();
        assert_eq!(*harness.state(), [Action::Reveal(portraits.to_owned())]);
    }

    /// The top line says what is open, and its list holds the recents: choosing one opens
    /// it.
    #[test]
    fn the_top_line_says_what_is_open_and_lists_the_recents() {
        let mut harness = wedding_collections();
        harness.run();
        let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
        assert_eq!(
            what.accesskit_node().value().as_deref(),
            Some("Folder: Wedding")
        );
        assert_eq!(
            what.accesskit_node().data().description(),
            Some("120 photos")
        );
        what.click();
        harness.run();
        // A check item, which the open folder would have checked.
        harness.get_by_label("Folder: Portraits").click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [Action::Open(PathBuf::from("/photos/Portraits"))]
        );
    }

    /// The box's list opens the folder it was built for, though the recents change while
    /// it is open.
    #[test]
    fn a_recent_chosen_after_the_list_changed_is_the_one_shown() {
        let moved = std::rc::Rc::new(std::cell::Cell::new(false));
        let during = moved.clone();
        let mut harness = sized(egui::vec2(320.0, 700.0), move |ui, actions| {
            let (folder, keys) = (wedding(), keys());
            // A folder opened elsewhere goes to the top while the list is open.
            let mut recent = recent();
            if during.get() {
                recent.insert(
                    0,
                    Recent {
                        kind: OpenKind::Folder,
                        path: Path::new("/photos/Newer"),
                        missing: None,
                    },
                );
            }
            let mut collections = Collections {
                folder: &folder,
                root: shown(&folder),
                counts: &HashMap::new(),
                recent: &recent,
                open: OPEN_ALL,
                tree: &BTreeMap::new(),
                inside: &HashMap::new(),
                keys: &keys,
                home: None,
                import: true,
                card: None,
            };
            PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
        });
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        harness.run();
        moved.set(true);
        harness.run();
        harness.get_by_label("Folder: Portraits").click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [Action::Open(PathBuf::from("/photos/Portraits"))]
        );
    }

    /// The open folder is checked in the box's list.
    #[test]
    fn the_open_folder_is_checked_among_the_recents() {
        let open = || {
            let Folder::Open(mut listing) = listing(3, true) else {
                unreachable!()
            };
            listing.name = "Portraits".to_owned();
            listing.path = PathBuf::from("/photos/Portraits");
            Folder::Open(listing)
        };
        let mut harness = collections_drawn(egui::vec2(320.0, 700.0), open, recent, OPEN_ALL, true);
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        harness.run();
        // The list's item, by its label, never the tree's row, by its name.
        let toggled: Vec<_> = harness
            .get_all_by_label("Folder: Portraits")
            .filter_map(|node| node.accesskit_node().data().toggled())
            .collect();
        assert_eq!(toggled, [egui::accesskit::Toggled::True]);
    }

    /// The top line while a folder is read, and after one could not be.
    #[test]
    fn the_top_line_says_a_folder_is_read_or_that_none_is_open() {
        let reading = || Folder::Opening {
            path: PathBuf::from("/photos/Wedding"),
        };
        let failed = || Folder::Failed {
            path: PathBuf::from("/photos/Gone"),
            reason: Some("the folder is missing".to_owned()),
        };
        for (folder, says) in [
            (
                Box::new(reading) as Box<dyn Fn() -> Folder>,
                "Reading Wedding…",
            ),
            (Box::new(failed), "No folder open"),
        ] {
            let mut harness =
                collections_drawn(egui::vec2(320.0, 700.0), folder, Vec::new, OPEN_ALL, true);
            harness.run();
            let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
            assert_eq!(what.accesskit_node().value().as_deref(), Some(says));
        }
    }

    /// A recent whose opening failed this run can be tried again from its submenu.
    #[test]
    fn a_recent_that_failed_can_be_tried_again() {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "Folder: Gone, not found")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::MenuItem, "Try Again")
            .click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [Action::Open(PathBuf::from("/photos/Gone"))]
        );
    }

    /// A folder row's menu opens from the keyboard too: the menu key and Shift+F10.
    #[test]
    fn a_folder_row_s_menu_opens_from_the_keyboard() {
        for (modifiers, key) in [
            (egui::Modifiers::NONE, egui::Key::Menu),
            (egui::Modifiers::SHIFT, egui::Key::F10),
        ] {
            let mut harness = wedding_collections();
            harness.run();
            harness
                .get_by_role_and_label(Role::TreeItem, "Edits")
                .focus();
            harness.run();
            harness.key_press_modifiers(modifiers, key);
            harness.run();
            harness
                .get_by_role_and_label(Role::MenuItem, "Open")
                .click();
            harness.run();
            assert_eq!(
                *harness.state(),
                [Action::Choose(PathBuf::from("/photos/Wedding/Edits"))],
                "{key:?}"
            );
        }
    }

    /// The open folder's chevron, and →, show its subfolders; ← hides them.
    #[test]
    fn the_open_folder_s_chevron_and_arrows_show_and_hide_its_subfolders() {
        let toggle = Action::ToggleTree(PathBuf::from("/photos/Wedding"));
        let mut hidden =
            collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, OPEN_ALL, false);
        hidden.run();
        hidden
            .get_by_role_and_label(Role::TreeItem, "Wedding")
            .focus();
        hidden.run();
        // ← on a closed row, and → on an open one, change nothing.
        hidden.key_press(egui::Key::ArrowLeft);
        hidden.run();
        assert!(hidden.state().is_empty());
        hidden.key_press(egui::Key::ArrowRight);
        hidden.run();
        assert_eq!(*hidden.state(), std::slice::from_ref(&toggle));
        // A click on the chevron, at the row's start.
        let mut shown = wedding_collections();
        shown.run();
        let row = shown.get_by_role_and_label(Role::TreeItem, "Wedding");
        let rect = row.rect();
        shown.event(egui::Event::PointerMoved(egui::pos2(
            rect.left() + 4.0,
            rect.center().y,
        )));
        shown.run();
        let at = egui::pos2(rect.left() + 4.0, rect.center().y);
        shown.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: true,
            modifiers: egui::Modifiers::NONE,
        });
        shown.event(egui::Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        shown.run();
        assert_eq!(*shown.state(), [toggle]);
    }

    /// A missing recent is marked in the list, with why, Locate… and Remove from the List.
    #[test]
    fn a_missing_recent_offers_locate_and_remove() {
        for (item, action) in [
            ("Locate…", Action::Locate(PathBuf::from("/photos/Gone"))),
            (
                "Remove from the List",
                Action::Remove(PathBuf::from("/photos/Gone")),
            ),
        ] {
            let mut harness = wedding_collections();
            harness.run();
            harness
                .get_by_role_and_label(Role::ComboBox, "What is open")
                .click();
            harness.run();
            harness
                .get_by_role_and_label(Role::MenuItem, "Folder: Gone, not found")
                .click();
            harness.run();
            let why =
                harness.get_by_label("This folder could not be opened. the folder is missing");
            assert!(why.accesskit_node().is_disabled());
            harness.get_by_role_and_label(Role::MenuItem, item).click();
            harness.run();
            assert_eq!(*harness.state(), [action], "{item}");
        }
    }

    /// The recents' list ends with Open Recent's Clear Menu, after a separator, which asks
    /// for the recents to be cleared; with none it is there, disabled, as Open Recent's is.
    #[test]
    fn the_recents_end_with_clear_menu_disabled_with_none() {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        harness.run();
        let ctx = egui::Context::default();
        apertrust_ui::install(&ctx, Theme::default());
        let (folder, recent, keys) = (wedding(), recent(), keys());
        let collections = Collections {
            folder: &folder,
            root: shown(&folder),
            counts: &HashMap::new(),
            recent: &recent,
            open: OPEN_ALL,
            tree: &BTreeMap::new(),
            inside: &HashMap::new(),
            keys: &keys,
            home: None,
            import: true,
            card: None,
        };
        let (entries, _) = recents_menu(&ctx, &collections);
        assert!(matches!(
            entries[entries.len() - 2..],
            [Entry::Separator, Entry::Item(_)]
        ));
        let clear = harness.get_by_role_and_label(Role::MenuItem, "Clear menu");
        assert!(!clear.accesskit_node().is_disabled());
        clear.click();
        harness.run();
        assert_eq!(*harness.state(), [Action::ClearRecents]);

        let mut none =
            collections_drawn(egui::vec2(320.0, 700.0), wedding, Vec::new, OPEN_ALL, true);
        none.run();
        none.get_by_role_and_label(Role::ComboBox, "What is open")
            .click();
        none.run();
        let clear = none.get_by_role_and_label(Role::MenuItem, "Clear menu");
        assert!(clear.accesskit_node().is_disabled());
    }

    /// ＋ holds the two ways to open with their keys, and New Library… to come, drawn
    /// disabled.
    #[test]
    fn plus_opens_a_folder_or_a_photo_and_offers_what_comes_later_disabled() {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, "New or open")
            .click();
        harness.run();
        let later = harness.get_by_role_and_label(Role::MenuItem, "New Library…");
        assert!(later.accesskit_node().is_disabled());
        let folder = harness.get_by_role_and_label(Role::MenuItem, "Open Folder…");
        assert!(!folder.accesskit_node().is_disabled());
        harness.get_by_role_and_label(Role::MenuItem, "Open…");
        folder.click();
        harness.run();
        assert_eq!(*harness.state(), [Action::OpenFolder]);
        // Its Open… is File › Open…'s, with its key.
        harness
            .get_by_role_and_label(Role::Button, "New or open")
            .click();
        harness.run();
        let open = harness.get_by_role_and_label(Role::MenuItem, "Open…");
        let keys = open
            .accesskit_node()
            .data()
            .keyboard_shortcut()
            .map(str::to_owned);
        open.click();
        harness.run();
        assert_eq!(keys.as_deref(), Some("Ctrl+O"));
        assert_eq!(*harness.state(), [Action::OpenFolder, Action::OpenFiles]);
    }

    /// Decision 90: Import… after ＋, in the focus order too, at the Tools panel's 320
    /// points; at 240, where the box would drop below 140 points, ＋'s first item instead,
    /// with its key. Either runs the Import action.
    #[test]
    fn import_follows_plus_and_goes_into_it_where_the_box_would_be_too_narrow() {
        let mut harness = wedding_collections();
        harness.run();
        let plus = harness
            .get_by_role_and_label(Role::Button, "New or open")
            .rect();
        let import = harness.get_by_role_and_label(Role::Button, "Import…");
        assert!(import.rect().left() > plus.right());
        import.click();
        harness.run();
        assert_eq!(*harness.state(), [Action::Import]);

        let mut narrow =
            collections_drawn(egui::vec2(240.0, 700.0), wedding, recent, OPEN_ALL, true);
        narrow.run();
        assert!(
            narrow
                .query_by_role_and_label(Role::Button, "Import…")
                .is_none()
        );
        narrow
            .get_by_role_and_label(Role::Button, "New or open")
            .click();
        narrow.run();
        let item = narrow.get_by_role_and_label(Role::MenuItem, "Import…");
        let keys = item
            .accesskit_node()
            .data()
            .keyboard_shortcut()
            .map(str::to_owned);
        assert_eq!(keys.as_deref(), Some("Ctrl+I"));
        item.click();
        narrow.run();
        assert_eq!(*narrow.state(), [Action::Import]);
    }

    /// ⋯ shows the open folder in the platform's file manager.
    #[test]
    fn collections_s_options_show_the_open_folder_in_the_file_manager() {
        let mut harness = wedding_collections();
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, "Collections options")
            .click();
        harness.run();
        let words = translator(&harness.ctx);
        let show = words.text(reveal::FILE_MANAGER.show_message());
        harness.get_by_role_and_label(Role::MenuItem, &show).click();
        harness.run();
        assert_eq!(
            *harness.state(),
            [Action::Reveal(PathBuf::from("/photos/Wedding"))]
        );
    }

    /// Photos opened alone, `active` the active one of `paths`.
    fn alone_of(paths: &[&str], active: usize) -> Folder {
        let paths: Vec<PathBuf> = paths.iter().map(PathBuf::from).collect();
        let cell = |path: &PathBuf| apertrust_engine::session::library::Photo {
            name: path.file_name().unwrap().to_string_lossy().into_owned(),
            size: 0,
            modified: None,
            edit: apertrust_engine::session::library::EditState::None,
            rating: Default::default(),
            fields: Default::default(),
        };
        let photos = paths.iter().map(cell).collect();
        Folder::Alone {
            paths,
            photos,
            active,
            thumbnails: Default::default(),
        }
    }

    /// A photo opened alone, as Open With opens one: the wireframe's IMG_2041.ARW.
    fn alone() -> Folder {
        alone_of(&["/Users/me/Pictures/2026-10 Lisbon/IMG_2041.ARW"], 0)
    }

    /// Two photos opened alone together, from two folders, the second active.
    fn two_alone() -> Folder {
        alone_of(
            &[
                "/Users/me/Pictures/2026-10 Lisbon/IMG_2041.ARW",
                "/Users/me/Pictures/Mountains/DSCF0001.RAF",
            ],
            1,
        )
    }

    /// Of photos opened alone together, Collections' top line names the active one, and
    /// Open This Folder opens its folder.
    #[test]
    fn of_several_photos_alone_the_active_one_s_folder_opens() {
        let mut harness =
            collections_drawn(egui::vec2(320.0, 400.0), two_alone, recent, OPEN_ALL, true);
        harness.run();
        let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
        assert_eq!(
            what.accesskit_node().value().as_deref(),
            Some("DSCF0001.RAF")
        );
        harness
            .get_by_role_and_label(Role::Button, "Open This Folder")
            .click();
        harness.run();
        let mountains = PathBuf::from("/Users/me/Pictures/Mountains");
        assert_eq!(*harness.state(), [Action::Open(mountains)]);
    }

    /// Collections for a photo alone: its top line names the photo, and Folders holds Open
    /// This Folder alone, which opens the photo's folder, as ⋯'s Open This Folder does; ⋯'s
    /// Show in Finder shows the photo in it.
    #[test]
    fn a_photo_alone_offers_its_folder_as_open_this_folder() {
        let lisbon = PathBuf::from("/Users/me/Pictures/2026-10 Lisbon");
        let mut harness =
            collections_drawn(egui::vec2(320.0, 400.0), alone, recent, OPEN_ALL, true);
        harness.run();
        let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
        assert_eq!(
            what.accesskit_node().value().as_deref(),
            Some("IMG_2041.ARW")
        );
        assert!(harness.query_by_role(Role::Tree).is_none());
        assert!(harness.query_by_label_contains("Up to").is_none());
        let this = harness.get_by_role_and_label(Role::Button, "Open This Folder");
        let described = this
            .accesskit_node()
            .data()
            .description()
            .map(str::to_owned);
        assert_eq!(
            described.as_deref(),
            Some("/Users/me/Pictures/2026-10 Lisbon")
        );
        this.click();
        harness.run();
        assert_eq!(*harness.state(), [Action::Open(lisbon.clone())]);
        let words = translator(&harness.ctx);
        let show = words.text(reveal::FILE_MANAGER.show_message());
        for (item, action) in [
            ("Open This Folder", Action::Open(lisbon.clone())),
            (
                show.as_str(),
                Action::ShowInFolder(lisbon.join("IMG_2041.ARW")),
            ),
        ] {
            harness.state_mut().clear();
            harness
                .get_by_role_and_label(Role::Button, "Collections options")
                .click();
            harness.run();
            harness.get_by_role_and_label(Role::MenuItem, item).click();
            harness.run();
            assert_eq!(*harness.state(), [action], "{item}");
        }
    }

    /// A folder row's right-click holds Show in Folder and Open, which chooses it.
    #[test]
    fn a_folder_row_s_right_click_shows_it_in_its_folder_or_opens_it() {
        let show = translator(&egui::Context::default()).text(reveal::FILE_MANAGER.show_message());
        for (item, action) in [
            (
                show.as_str(),
                Action::ShowInFolder(PathBuf::from("/photos/Wedding/Selects")),
            ),
            (
                "Open",
                Action::Choose(PathBuf::from("/photos/Wedding/Selects")),
            ),
        ] {
            let mut harness = wedding_collections();
            harness.run();
            harness
                .get_by_role_and_label(Role::TreeItem, "Selects")
                .click_secondary();
            harness.run();
            harness.get_by_role_and_label(Role::MenuItem, item).click();
            harness.run();
            assert_eq!(*harness.state(), [action], "{item}");
        }
    }

    /// Folder mode shows Folders alone in Collections: Albums and Smart albums come with
    /// the library. Collections' header and the Folders row each open or close their own.
    #[test]
    fn collections_holds_folders_alone_and_its_header_and_the_folders_row_toggle() {
        let mut harness = collections_drawn(
            egui::vec2(320.0, 700.0),
            || Folder::None,
            Vec::new,
            OPEN_ALL,
            true,
        );
        harness.run();
        for title in ["Albums", "Smart albums"] {
            assert!(harness.query_by_label(title).is_none(), "{title}");
        }
        // The top line says none is open; the tree shows nothing.
        let what = harness.get_by_role_and_label(Role::ComboBox, "What is open");
        assert_eq!(
            what.accesskit_node().value().as_deref(),
            Some("No folder open")
        );
        assert!(harness.query_by_role(Role::Tree).is_none());
        harness
            .get_by_role_and_label(Role::Button, "Collections")
            .click();
        harness.run();
        harness
            .get_by_role_and_label(Role::Button, "Folders")
            .click();
        harness.run();
        assert_eq!(*harness.state(), [Action::Toggle, Action::ToggleFolders]);
    }

    /// With Folders closed, Collections keeps its top line and hides the tree.
    #[test]
    fn a_closed_folders_group_hides_the_tree_but_not_collections_s_top_line() {
        let open = Open {
            collections: true,
            folders: false,
        };
        let mut harness = collections_drawn(egui::vec2(320.0, 700.0), wedding, recent, open, true);
        harness.run();
        harness.get_by_role_and_label(Role::ComboBox, "What is open");
        for hidden in ["Wedding", "Edits"] {
            assert!(harness.query_by_label(hidden).is_none(), "{hidden}");
        }
    }

    /// A folder whose name is too long for the panel is cut in its middle, in the top line
    /// and in the tree, where its count stays whole.
    #[test]
    fn a_long_name_is_cut_in_its_middle() {
        let long = || {
            let Folder::Open(mut listing) = listing(212, true) else {
                unreachable!()
            };
            listing.name = "2026-10 Lisbon, Sintra and the Atlantic coast, every day".to_owned();
            listing.path = PathBuf::from("/photos").join(&listing.name);
            Folder::Open(listing)
        };
        let mut harness =
            collections_drawn(egui::vec2(240.0, 400.0), long, Vec::new, OPEN_ALL, true);
        harness.run();
        let texts: Vec<String> = harness
            .output()
            .shapes
            .iter()
            .filter_map(|shape| match &shape.shape {
                egui::Shape::Text(text) => Some(text.galley.text().to_owned()),
                _ => None,
            })
            .collect();
        let top = texts
            .iter()
            .find(|text| text.starts_with("Folder: "))
            .expect("the top line");
        assert!(top.contains('…') && top.ends_with('y'), "{top}");
        assert!(texts.iter().any(|text| text == "212"), "{texts:?}");
        let row = texts
            .iter()
            .find(|text| text.starts_with("2026-10") && text.ends_with("day"))
            .expect("the tree's row");
        assert!(row.contains('…'), "{row}");
    }

    /// The Viewer's empty state over a slot, with what it asked for.
    fn card(what: Folder) -> Harness<'static, Vec<Action>> {
        card_sized(egui::vec2(320.0, 700.0), what)
    }

    fn card_sized(size: egui::Vec2, what: Folder) -> Harness<'static, Vec<Action>> {
        sized(size, move |ui, actions| {
            let slot = ui.ctx().content_rect();
            let surround = theme(ui.ctx()).colors.photo_surround;
            ui.painter().rect_filled(slot, 0.0, surround);
            let keys = Keys {
                folder: Some("Ctrl+Shift+O".to_owned()),
                files: Some("Ctrl+O".to_owned()),
                import: None,
            };
            actions.extend(empty_state(ui, slot, Empty::of(&what), &keys));
        })
    }

    /// With nothing open, one quiet line and no card: the ways in are File's, Collections',
    /// the keys' and Open Recent's.
    #[test]
    fn with_nothing_open_one_line_says_so_with_no_card() {
        let mut harness = card(Folder::None);
        harness.run();
        harness.get_by_label("No folder open");
        assert!(harness.query_by_label("Open Folder…").is_none());
        assert!(harness.query_by_label("Open…").is_none());
        assert!(harness.state().is_empty());
    }

    /// A failed folder's card offers both ways to open, the keys its buttons' shortcuts.
    #[test]
    fn a_failed_folder_s_card_offers_both_ways_to_open() {
        let failed = Folder::Failed {
            path: PathBuf::from("/photos/gone"),
            reason: Some("the folder is missing".to_owned()),
        };
        let mut harness = card(failed);
        harness.run();
        let folder = harness.get_by_label("Open Folder…");
        // The keys are the button's shortcut, not part of its name.
        assert_eq!(
            folder.accesskit_node().data().keyboard_shortcut(),
            Some("Ctrl+Shift+O")
        );
        folder.click();
        harness.run();
        harness.get_by_label("Open…").click();
        harness.run();
        assert_eq!(*harness.state(), [Action::OpenFolder, Action::OpenFiles]);
    }

    #[test]
    fn a_folder_with_no_raws_a_failed_one_and_one_with_no_photo_chosen_each_say_so() {
        // With no raws, the line a folder with raws has: the Browser says there are none.
        let mut empty = card(listing(0, true));
        empty.run();
        empty.get_by_label("No photo selected");
        assert!(empty.query_by_label("No photos available").is_none());
        assert!(empty.query_by_label("Open Folder…").is_none());
        assert!(empty.query_by_label("Open…").is_none());

        let failed = Folder::Failed {
            path: PathBuf::from("/photos/gone"),
            reason: Some("the folder is missing".to_owned()),
        };
        let mut failed = card(failed);
        failed.run();
        failed.get_by_label("Could not open /photos/gone: the folder is missing");

        let cancelled = Folder::Failed {
            path: PathBuf::from("/photos/slow"),
            reason: None,
        };
        let mut cancelled = card(cancelled);
        cancelled.run();
        cancelled.get_by_label("Reading /photos/slow was cancelled");

        let mut chosen = card(wedding());
        chosen.run();
        // A line alone: nothing more to read, and no card drawn under it.
        chosen.get_by_label("No photo selected");
        assert!(chosen.query_by_label("Choose one in the Browser").is_none());
        let raised = theme(&chosen.ctx).colors.raised;
        let filled = |shape: &egui::epaint::ClippedShape| matches!(&shape.shape, egui::Shape::Rect(rect) if rect.fill == raised);
        assert!(!chosen.output().shapes.iter().any(filled));
        // On the surround, so in the surround's text colour, which reads on every background.
        let colour = chosen
            .output()
            .shapes
            .iter()
            .find_map(|shape| match &shape.shape {
                egui::Shape::Text(text) if text.galley.text() == "No photo selected" => {
                    text.galley.job.sections.first().map(|s| s.format.color)
                }
                _ => None,
            });
        let on_surround = theme(&chosen.ctx).colors.text_on_surround();
        assert_eq!(colour, Some(on_surround));
        // Nothing open, and a folder with no raws, are a line alone too, as quiet.
        let mut start = card(Folder::None);
        start.run();
        assert!(!start.output().shapes.iter().any(filled));
        assert!(!empty.output().shapes.iter().any(filled));
    }

    #[test]
    fn the_browser_says_a_folder_has_no_raws_and_nothing_in_the_other_states() {
        let ctx = egui::Context::default();
        apertrust_ui::install(&ctx, Theme::default());
        assert_eq!(
            Empty::of(&listing(0, true)).browser_says(&ctx).as_deref(),
            Some("No photos available")
        );
        for folder in [Folder::None, wedding(), listing(0, false)] {
            assert_eq!(Empty::of(&folder).browser_says(&ctx), None);
            assert_eq!(Empty::of(&folder).browser_hint(&ctx), None);
        }
        // The hint only where the folder's listing found subfolders.
        assert_eq!(Empty::of(&listing(0, true)).browser_hint(&ctx), None);
        let Folder::Open(mut parent) = listing(0, true) else {
            unreachable!()
        };
        parent.subfolders = vec!["Day 1".to_owned()];
        assert_eq!(
            Empty::of(&Folder::Open(parent))
                .browser_hint(&ctx)
                .as_deref(),
            Some("Choose a subfolder in Collections.")
        );
    }

    /// The Photos tab's Collections in the dark and light themes, and the Viewer with
    /// nothing open, photographed as the app draws them.
    #[test]
    fn the_photos_tab_and_the_empty_state_are_photographed() {
        let mut results = egui_kittest::SnapshotResults::new();
        // The wireframe's folder: a long trip, its days and its panoramas.
        let lisbon = || {
            let Folder::Open(mut listing) = listing(212, true) else {
                unreachable!()
            };
            listing.name = "2026-10 Lisbon".to_owned();
            listing.path = PathBuf::from("/Users/me/Pictures/2026-10 Lisbon");
            listing.subfolders = ["Day 1 Alfama", "Day 2 Sintra", "Panoramas"]
                .map(str::to_owned)
                .to_vec();
            Folder::Open(listing)
        };
        for (which, name) in [
            (Builtin::Dark, "photos-tab"),
            (Builtin::Light, "photos-tab-light"),
        ] {
            let mut tab = themed(
                Theme::builtin(which),
                egui::vec2(320.0, 360.0),
                move |ui, actions| {
                    let panel = theme(ui.ctx()).colors.panel;
                    ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
                    let (folder, recent, keys) = (lisbon(), recent(), keys());
                    // Day 1 opened and listed, Panoramas listed with none, Day 2 not yet.
                    let trip = Path::new("/Users/me/Pictures/2026-10 Lisbon");
                    let day = trip.join("Day 1 Alfama");
                    let parts = ["Evening", "Morning"].map(str::to_owned).to_vec();
                    let inside = HashMap::from([
                        (day.clone(), Ok(parts)),
                        (trip.join("Panoramas"), Ok(Vec::new())),
                    ]);
                    let tree = BTreeMap::from([(day, true)]);
                    let mut collections = Collections {
                        folder: &folder,
                        root: shown(&folder),
                        counts: &HashMap::new(),
                        recent: &recent,
                        open: OPEN_ALL,
                        tree: &tree,
                        inside: &inside,
                        keys: &keys,
                        home: None,
                        import: true,
                        card: None,
                    };
                    PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
                },
            );
            tab.run();
            tab.snapshot(name);
            results.extend(tab.take_snapshot_results());
        }
        // Day 1 chosen in the tree: the root stays at its top and in the top line.
        let mut chosen = themed(
            Theme::builtin(Builtin::Dark),
            egui::vec2(320.0, 360.0),
            move |ui, actions| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
                let trip = Path::new("/Users/me/Pictures/2026-10 Lisbon");
                let day = trip.join("Day 1 Alfama");
                let Folder::Open(mut listing) = listing(48, true) else {
                    unreachable!()
                };
                listing.name = "Day 1 Alfama".to_owned();
                listing.path = day.clone();
                listing.subfolders = ["Evening", "Morning"].map(str::to_owned).to_vec();
                let (folder, recent, keys) = (Folder::Open(listing), recent(), keys());
                let days = ["Day 1 Alfama", "Day 2 Sintra", "Panoramas"];
                let inside = HashMap::from([
                    (trip.to_owned(), Ok(days.map(str::to_owned).to_vec())),
                    (trip.join("Panoramas"), Ok(Vec::new())),
                ]);
                let tree = BTreeMap::from([(day, true)]);
                let mut collections = Collections {
                    folder: &folder,
                    root: Some(trip),
                    counts: &HashMap::from([(trip.to_owned(), 212)]),
                    recent: &recent,
                    open: OPEN_ALL,
                    tree: &tree,
                    inside: &inside,
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
            },
        );
        chosen.run();
        chosen.snapshot("photos-tab-chosen");
        results.extend(chosen.take_snapshot_results());

        // A photo alone, as the wireframe's one-photo column draws it.
        let mut tab = themed(
            Theme::builtin(Builtin::Dark),
            egui::vec2(320.0, 360.0),
            move |ui, actions| {
                let panel = theme(ui.ctx()).colors.panel;
                ui.painter().rect_filled(ui.max_rect(), 0.0, panel);
                let (folder, recent, keys) = (alone(), recent(), keys());
                let mut collections = Collections {
                    folder: &folder,
                    root: None,
                    counts: &HashMap::new(),
                    recent: &recent,
                    open: OPEN_ALL,
                    tree: &BTreeMap::new(),
                    inside: &HashMap::new(),
                    keys: &keys,
                    home: None,
                    import: true,
                    card: None,
                };
                PanelBody::new().show(ui, |ui| actions.extend(drawn(ui, &mut collections)));
            },
        );
        tab.run();
        tab.snapshot("photos-tab-alone");
        results.extend(tab.take_snapshot_results());

        let mut card = card_sized(egui::vec2(640.0, 360.0), Folder::None);
        card.run();
        card.snapshot("nothing-open");
        results.extend(card.take_snapshot_results());
    }
}
