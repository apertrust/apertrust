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

//! The Import tool's Source group (decision 85; `docs/gui.md`, The Import tool): where to
//! import from, a card or drive mounted as the sheet opened, or a folder of Pictures', Home's
//! or a volume's tree.
//!
//! - **Places** ([`Places`]): the volumes `ListVolumes` listed as the sheet opened, cards
//!   first, each by its name, then Pictures, Home and the person's own places ([`Listed`]).
//!   On Android, the volumes Android reports in their place, read on a thread of their own
//!   as the sheet opens and taken in on the frame they come, never waited for
//!   (`android::volumes`; decision 122).
//! - **＋, − and ↺** by the list's label, darktable's: ＋ asks the system's folder chooser
//!   for a place of the person's own ([`Places::add`]); − removes the place chosen, or hides
//!   Pictures, Home or the volumes, and forgets the place and folder last used
//!   ([`Places::remove`]); ↺ lists Pictures, Home and the volumes again, the person's own
//!   places kept ([`Places::reset`]). A card is listed whatever is hidden, and − is
//!   disabled on it: the sheet opens on a card (decision 85).
//! - **Folders:** Collections' tree of the place chosen, at most 8 rows tall, each level
//!   asked for with `SourceSubfolders` as it opens, a level that cannot be read saying why
//!   in its row; a card's shows its `DCIM` chosen.
//! - **Choosing** a place or a folder makes it the source, which the sheet lists again
//!   with a new `ListSource`, cancelling the one before, and keeps as `import.place` and
//!   `import.folder`, written at once.
//! - **At opening** the card Import… is marked for is chosen, where it is among the
//!   volumes ([`Places::prefer`]), else the first card among them, where one is in; else
//!   the place and folder last used stay.
//! - ↑ and ↓ move along a list, Return or Space chooses.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};

use apertrust_engine::session::library::{Places as Folders, Volume};
use apertrust_engine::session::{Command, LibraryCommand, LibraryEvent};
use apertrust_ui::Tip as _;
use apertrust_ui::components::IconButton;
use apertrust_ui::i18n::{Args, Translator};
use apertrust_ui::{Icon, theme};
use eframe::egui::{self, UiBuilder};

use super::Source;
use crate::format::last_part;
use crate::tree_row::TreeRow;

/// How many rows the Folders tree shows at most before it scrolls.
const MOST_ROWS: f32 = 8.0;

/// What a place is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// A camera card, a volume holding a `DCIM` folder at its top.
    Card,
    /// Another volume; `removable` where the system takes it for one.
    Drive {
        removable: bool,
    },
    Pictures,
    Home,
    /// A folder the person added with ＋; `removable` where it lies on a card or a volume
    /// the system takes for removable.
    Own {
        removable: bool,
    },
}

/// The places listed besides the cards, as the settings keep them: the person's own,
/// `import.places`, and whether Pictures, Home and the other volumes are listed,
/// `import.show_pictures`, `import.show_home` and `import.show_mounted`, darktable's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Listed {
    pub own: Vec<PathBuf>,
    pub pictures: bool,
    pub home: bool,
    pub volumes: bool,
}

impl Default for Listed {
    /// Every place listed, none of the person's own.
    fn default() -> Self {
        Listed {
            own: Vec::new(),
            pictures: true,
            home: true,
            volumes: true,
        }
    }
}

impl Listed {
    /// As the settings keep it, each key in full with its value as text.
    pub fn kept(&self) -> [(&'static str, String); 4] {
        let own: Vec<String> = (self.own.iter()).map(|p| p.display().to_string()).collect();
        [
            ("import.places", crate::settings::list_text(&own)),
            ("import.show_pictures", self.pictures.to_string()),
            ("import.show_home", self.home.to_string()),
            ("import.show_mounted", self.volumes.to_string()),
        ]
    }
}

/// What Places asked this frame: the source a place chosen makes, the folder chooser for
/// a place of the person's own, and whether what is listed changed, to keep.
#[derive(Debug, Default)]
pub struct PlacesAsked {
    pub source: Option<Source>,
    pub add: bool,
    pub changed: bool,
}

/// One of Places' rows.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Place {
    /// Its folder: a volume's mount point, Pictures, Home or a folder of the person's own.
    pub root: PathBuf,
    /// A volume's name, or the name of a folder of the person's own; Pictures and Home take
    /// their words.
    pub name: String,
    pub kind: Kind,
}

impl Place {
    /// Its name in `words`.
    fn shown(&self, words: &Translator) -> String {
        match self.kind {
            Kind::Pictures => words.text("import-place-pictures"),
            Kind::Home => words.text("import-place-home"),
            Kind::Card | Kind::Drive { .. } | Kind::Own { .. } => self.name.clone(),
        }
    }

    fn icon(&self) -> Icon {
        match self.kind {
            Kind::Card => Icon::Camera,
            Kind::Drive { .. } => Icon::HardDrive,
            Kind::Pictures | Kind::Home | Kind::Own { .. } => Icon::Folder,
        }
    }

    /// Whether its photos are on this computer already: a place on no removable volume.
    pub fn local(&self) -> bool {
        matches!(
            self.kind,
            Kind::Pictures
                | Kind::Home
                | Kind::Drive { removable: false }
                | Kind::Own { removable: false }
        )
    }
}

/// The Source group's state: the volumes, the place and the folder chosen, and its tree.
#[derive(Debug, Default)]
pub struct Places {
    /// The volumes listed as the sheet opened, once `Volumes` has come.
    volumes: Option<Vec<Volume>>,
    /// The person's folders, Pictures and Home among them.
    folders: Folders,
    /// The places listed besides the cards.
    shows: Listed,
    /// The place chosen, by its root, and the folder in its tree.
    place: Option<PathBuf>,
    folder: Option<PathBuf>,
    /// Each folder's subfolders as listed, or why it cannot be read.
    listed: HashMap<PathBuf, Result<Vec<String>, String>>,
    /// The folders asked for and not answered yet.
    asking: BTreeSet<PathBuf>,
    /// The tree's folders open.
    expanded: BTreeSet<PathBuf>,
    /// Whether the first volumes have come: the card among them is chosen then.
    opened: bool,
    /// The card to choose among the first volumes, by its mount point, before the first.
    preferred: Option<PathBuf>,
    /// What to send the session, sent as the sheet draws.
    commands: Vec<Command>,
    /// The volumes Android reports, read on a thread of their own as the sheet opens,
    /// which take the place of the session's (decision 122).
    #[cfg(target_os = "android")]
    android: Option<std::sync::mpsc::Receiver<Vec<Volume>>>,
}

impl Places {
    /// Source with the person's `folders`, on `place` and `folder` as last used, by their
    /// paths, empty for none: the first frame asks for the volumes.
    pub fn new(folders: Folders, place: &str, folder: &str) -> Self {
        let path = |text: &str| (!text.is_empty()).then(|| PathBuf::from(text));
        let mut places = Places {
            folders,
            place: path(place),
            folder: path(folder),
            commands: vec![Command::Library(LibraryCommand::ListVolumes)],
            #[cfg(target_os = "android")]
            android: Some(crate::android::volumes::listed()),
            ..Places::default()
        };
        // The tree opens from the place down to the folder's parent, the folder's row in
        // sight; the place itself as the folder, or one outside it, opens the place alone.
        if let Some(place) = places.place.clone() {
            let parent = (places.folder.as_deref())
                .and_then(Path::parent)
                .filter(|parent| parent.starts_with(&place));
            let open: Vec<PathBuf> = parent.map_or_else(
                || vec![place.clone()],
                |parent| {
                    (parent.ancestors())
                        .take_while(|folder| folder.starts_with(&place))
                        .map(Path::to_owned)
                        .collect()
                },
            );
            for folder in open.iter().rev() {
                places.open(folder);
            }
        }
        places
    }

    /// Lists the places `listed` keeps besides the cards.
    pub fn listed(&mut self, listed: Listed) {
        self.shows = listed;
    }

    /// The places listed besides the cards, as the settings keep them.
    pub fn kept_listed(&self) -> [(&'static str, String); 4] {
        self.shows.kept()
    }

    /// Chooses the card at `root` as the first volumes come, where it is among them, in
    /// place of the first card: the card Import… is marked for (decision 85).
    pub fn prefer(&mut self, root: Option<&Path>) {
        self.preferred = root.map(Path::to_owned);
    }

    /// What to send the session now.
    pub fn take_commands(&mut self) -> Vec<Command> {
        std::mem::take(&mut self.commands)
    }

    /// Every place listed: cards first, then the other volumes, Pictures, Home and the
    /// person's own places, as [`Listed`] lists them.
    pub fn places(&self) -> Vec<Place> {
        let volumes = self.volumes.iter().flatten();
        let (cards, drives): (Vec<&Volume>, Vec<&Volume>) = volumes.partition(|v| v.card);
        let drives = drives.into_iter().filter(|_| self.shows.volumes);
        let mut places: Vec<Place> = (cards.into_iter().chain(drives))
            .map(|volume| Place {
                root: volume.mount_point.clone(),
                name: volume.name.clone(),
                kind: if volume.card {
                    Kind::Card
                } else {
                    Kind::Drive {
                        removable: volume.removable,
                    }
                },
            })
            .collect();
        let folders = [
            (&self.folders.pictures, Kind::Pictures, self.shows.pictures),
            (&self.folders.home, Kind::Home, self.shows.home),
        ];
        for (root, kind, listed) in folders {
            if let Some(root) = root.as_ref().filter(|_| listed) {
                places.push(Place {
                    root: root.clone(),
                    name: String::new(),
                    kind,
                });
            }
        }
        for root in &self.shows.own {
            let removable = (self.volumes.iter().flatten())
                .any(|v| (v.removable || v.card) && root.starts_with(&v.mount_point));
            places.push(Place {
                root: root.clone(),
                name: last_part(root),
                kind: Kind::Own { removable },
            });
        }
        places
    }

    /// Adds `folder` as a place of the person's own, at the end, unless it is a place
    /// already, and chooses it, as darktable's ＋ does; Pictures, Home or a volume hidden
    /// is listed again instead. Returns the source it makes.
    pub fn add(&mut self, folder: &Path) -> Option<Source> {
        let is = |root: &Option<PathBuf>| root.as_deref() == Some(folder);
        let volume = (self.volumes.iter().flatten()).any(|v| !v.card && v.mount_point == folder);
        if is(&self.folders.pictures) {
            self.shows.pictures = true;
        } else if is(&self.folders.home) {
            self.shows.home = true;
        } else if volume {
            self.shows.volumes = true;
        } else if !self.places().iter().any(|place| place.root == folder) {
            self.shows.own.push(folder.to_owned());
        }
        self.choose(folder)
    }

    /// Removes the place chosen, as darktable's − does: a place of the person's own is
    /// removed, Pictures or Home hidden, and a volume hides the volumes but the cards; the
    /// place and folder last used are forgotten, the source listed staying until another
    /// is chosen. Returns whether it removed one: none is chosen, or a card is.
    pub fn remove(&mut self) -> bool {
        let Some(place) = self.chosen() else {
            return false;
        };
        match place.kind {
            Kind::Card => return false,
            Kind::Drive { .. } => self.shows.volumes = false,
            Kind::Pictures => self.shows.pictures = false,
            Kind::Home => self.shows.home = false,
            Kind::Own { .. } => self.shows.own.retain(|root| *root != place.root),
        }
        self.place = None;
        self.folder = None;
        self.expanded.clear();
        true
    }

    /// Lists Pictures, Home and the volumes again, the person's own places kept, as
    /// darktable's ↺ does. Returns whether that changed what is listed.
    pub fn reset(&mut self) -> bool {
        let listed = Listed {
            own: self.shows.own.clone(),
            ..Listed::default()
        };
        let changed = listed.pictures != self.shows.pictures
            || listed.home != self.shows.home
            || listed.volumes != self.shows.volumes;
        self.shows = listed;
        changed
    }

    /// Where the folder chooser for a place of the person's own starts: the folder chosen,
    /// else the place, as darktable's starts at the place last used.
    pub fn add_start(&self) -> Option<PathBuf> {
        self.folder.clone().or_else(|| self.place.clone())
    }

    /// The place chosen, where it is one of the places.
    pub fn chosen(&self) -> Option<Place> {
        let root = self.place.as_ref()?;
        self.places().into_iter().find(|place| place.root == *root)
    }

    /// The source the place and the folder chosen make, where there is one.
    pub fn source(&self) -> Option<Source> {
        let folder = self.folder.clone().or_else(|| self.place.clone())?;
        let place = self.chosen();
        let card = place.as_ref().is_some_and(|p| p.kind == Kind::Card);
        let name = match &place {
            Some(place) if card => place.name.clone(),
            _ => last_part(&folder),
        };
        Some(Source { folder, name, card })
    }

    /// The place and folder chosen, as `import.place` and `import.folder` keep them.
    pub fn kept(&self) -> [(&'static str, String); 2] {
        let text = |path: &Option<PathBuf>| {
            (path.as_ref()).map_or_else(String::new, |p| p.display().to_string())
        };
        [
            ("import.place", text(&self.place)),
            ("import.folder", text(&self.folder)),
        ]
    }

    /// Takes in one of the library's events, its own: the volumes, and a folder's
    /// subfolders it asked for. Returns the source as the first volumes come: a card among
    /// them chosen, else the place kept, now known for a card or not.
    pub fn receive(&mut self, event: &LibraryEvent) -> Option<Source> {
        match event {
            // On Android, those Android reports take the session's place as they come
            // ([`Places::poll`]): it reads every mount the system has.
            LibraryEvent::Volumes { .. } if cfg!(target_os = "android") => None,
            LibraryEvent::Volumes { volumes } => self.came(volumes),
            LibraryEvent::SubfoldersOf {
                folder,
                names,
                unreadable,
                ..
            } if self.asking.remove(folder) => {
                let listed = match unreadable {
                    Some(why) => Err(why.clone()),
                    None => Ok(names.clone()),
                };
                self.listed.insert(folder.clone(), listed);
                None
            }
            _ => None,
        }
    }

    /// On Android, takes in the volumes Android reports once they have been read, never
    /// waiting for them, another frame asked of `ctx` while they are read. Returns the
    /// source as they come, as [`Places::receive`] does the session's on the desktop.
    #[cfg(target_os = "android")]
    pub fn poll(&mut self, ctx: &egui::Context) -> Option<Source> {
        use std::sync::mpsc::TryRecvError;
        let volumes = match self.android.as_ref()?.try_recv() {
            Ok(volumes) => volumes,
            Err(TryRecvError::Empty) => {
                ctx.request_repaint();
                return None;
            }
            Err(TryRecvError::Disconnected) => Vec::new(),
        };
        self.android = None;
        self.came(&volumes)
    }

    /// The session's volumes are taken in as they come, on the desktop.
    #[cfg(not(target_os = "android"))]
    pub fn poll(&mut self, _ctx: &egui::Context) -> Option<Source> {
        None
    }

    /// Takes in the volumes listed. Returns the source as the first come, as
    /// [`Places::receive`] says.
    fn came(&mut self, volumes: &[Volume]) -> Option<Source> {
        self.volumes = Some(volumes.to_vec());
        if std::mem::replace(&mut self.opened, true) {
            return None;
        }
        // The card preferred, else the first card, is chosen, unless it is the place kept;
        // then, as every place kept, it is told now for what it is, a card by its name.
        let preferred = (self.preferred.as_ref()).and_then(|root| {
            (volumes.iter()).find(|volume| volume.card && volume.mount_point == *root)
        });
        let card = preferred.or_else(|| volumes.iter().find(|volume| volume.card));
        match card.map(|card| card.mount_point.clone()) {
            Some(root) if self.place.as_ref() != Some(&root) => self.choose(&root),
            _ => self.source(),
        }
    }

    /// Chooses the place at `root`, a card's `DCIM` its folder, else the place itself.
    /// Returns the source it makes.
    pub fn choose(&mut self, root: &Path) -> Option<Source> {
        self.place = Some(root.to_owned());
        let card = self.chosen().is_some_and(|place| place.kind == Kind::Card);
        let folder = if card {
            root.join("DCIM")
        } else {
            root.to_owned()
        };
        self.expanded.clear();
        self.open(root);
        self.folder = Some(folder);
        self.source()
    }

    /// Chooses the folder `folder` of the place's tree. Returns the source it makes.
    pub fn choose_folder(&mut self, folder: &Path) -> Option<Source> {
        self.folder = Some(folder.to_owned());
        self.source()
    }

    /// Opens `folder` in the tree, asking for its subfolders where they have not come.
    fn open(&mut self, folder: &Path) {
        self.expanded.insert(folder.to_owned());
        if !self.listed.contains_key(folder) && self.asking.insert(folder.to_owned()) {
            let folder = folder.to_owned();
            (self.commands).push(Command::Library(LibraryCommand::SourceSubfolders {
                folder,
            }));
        }
    }

    /// What the group says after its title while closed: "Card: EOS_DIGITAL", or the
    /// folder's name.
    pub fn summary(&self, words: &Translator) -> Option<String> {
        let source = self.source()?;
        if !source.card {
            return Some(source.name);
        }
        let mut args = Args::new();
        args.set("name", source.name);
        Some(words.text_with("import-source-card", Some(&args)))
    }

    /// Places: its label with ＋, − and ↺, then a row for each place. Returns what was
    /// asked: the source a place chosen makes, the folder chooser for a place of the
    /// person's own, or a change to what is listed, made here.
    pub fn show_places(&mut self, ui: &mut egui::Ui, words: &Translator) -> PlacesAsked {
        let t = theme(ui.ctx());
        let label = words.text("import-places");
        let chosen_kind = self.chosen().map(|place| place.kind);
        let removable = chosen_kind.is_some_and(|kind| kind != Kind::Card);
        let mut asked = PlacesAsked::default();
        ui.horizontal(|ui| {
            ui.set_height(t.sizes.panel_line);
            ui.label(egui::RichText::new(&label).color(t.colors.text_secondary));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let button = |ui: &mut egui::Ui, icon, name: &str, tip: Option<&str>, on| {
                    let name = words.text(name);
                    let mut button = IconButton::new(icon, &name).size(t.sizes.field);
                    let tip = tip.map(|tip| words.text(tip));
                    if let Some(tip) = &tip {
                        button = button.tip(tip);
                    }
                    button.enabled(on).show(ui).clicked()
                };
                if button(ui, Icon::Reset, "import-places-reset", None, true) {
                    asked.changed = self.reset();
                }
                let card = chosen_kind == Some(Kind::Card);
                let tip = card.then_some("import-places-remove-card");
                if button(ui, Icon::Minus, "import-places-remove", tip, removable) {
                    asked.changed = self.remove();
                }
                asked.add = button(ui, Icon::Plus, "import-places-add", None, true);
            });
        });
        let places = self.places();
        let mut chosen = None;
        let ids: Vec<egui::Id> = (0..places.len())
            .map(|at| egui::Id::unique(("import place", at)))
            .collect();
        // A list to screen readers, named by its label.
        let list = UiBuilder::new()
            .id_salt("import places")
            .accessibility_role(egui::Role::List)
            .accessibility_label(&label);
        ui.scope_builder(list, |ui| {
            ui.spacing_mut().item_spacing.y = 0.0;
            for (at, place) in places.iter().enumerate() {
                let name = place.shown(words);
                let (response, _) = TreeRow {
                    id: Some(ids[at]),
                    level: 1,
                    name: &name,
                    expanded: None,
                    mark: None,
                    icon: Some(place.icon()),
                    count: None,
                    chosen: self.place.as_ref() == Some(&place.root),
                    enabled: true,
                    role: egui::Role::ListItem,
                    label: None,
                }
                .show(ui);
                if chose(ui, &response, &ids, at) {
                    chosen = Some(place.root.clone());
                }
            }
        });
        asked.source = chosen.and_then(|root| self.choose(&root));
        asked
    }

    /// Folders: the tree of the place chosen, at most 8 rows tall, each folder's subfolders
    /// asked for as it opens. Returns the source a folder chosen makes.
    pub fn show_folders(&mut self, ui: &mut egui::Ui, words: &Translator) -> Option<Source> {
        let t = theme(ui.ctx());
        let place = self.chosen()?;
        let local = place.local().then(|| words.text("import-folders-local"));
        let mut rows = Vec::new();
        self.rows(&place.root, 1, &mut rows);
        let mut toggled = None;
        let mut chosen = None;
        let title = words.text("import-folders");
        label_line(ui, &title);
        {
            let most = MOST_ROWS * t.sizes.panel_line;
            // A tree to screen readers, as Collections' Folders is, named by its label.
            let tree = UiBuilder::new()
                .id_salt("import folders tree")
                .accessibility_role(egui::Role::Tree)
                .accessibility_label(&title);
            egui::ScrollArea::vertical()
                .id_salt("import folders")
                .max_height(most)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    ui.scope_builder(tree, |ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        let ids: Vec<egui::Id> = (rows.iter())
                            .map(|row| egui::Id::unique(("import folder", &row.path)))
                            .collect();
                        for (at, row) in rows.iter().enumerate() {
                            let name = match (&row.unreadable, at) {
                                (Some(why), _) => why.clone(),
                                (None, 0) => place.shown(words),
                                (None, _) => last_part(&row.path),
                            };
                            let (response, chevron) = TreeRow {
                                id: Some(ids[at]),
                                level: row.level,
                                name: &name,
                                expanded: row.expanded,
                                mark: None,
                                icon: Some(Icon::Folder),
                                count: None,
                                chosen: self.folder.as_ref() == Some(&row.path),
                                enabled: row.unreadable.is_none(),
                                role: egui::Role::TreeItem,
                                label: None,
                            }
                            .show(ui);
                            let response = match &local {
                                Some(local) => response.tip(local),
                                None => response,
                            };
                            let on_chevron = response.clicked()
                                && (response.interact_pointer_pos())
                                    .is_some_and(|at| chevron.contains(at));
                            // ← closes a folder, → opens it, as Collections' tree's keys do.
                            let key = |key: egui::Key| {
                                response.has_focus()
                                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key))
                            };
                            let (left, right) =
                                (key(egui::Key::ArrowLeft), key(egui::Key::ArrowRight));
                            let keyed = match row.expanded {
                                Some(open) => (left && open) || (right && !open),
                                None => false,
                            };
                            if row.expanded.is_some() && (on_chevron || keyed) {
                                toggled = Some(row.path.clone());
                            } else if row.unreadable.is_none() && chose(ui, &response, &ids, at) {
                                chosen = Some(row.path.clone());
                            }
                        }
                    });
                });
        }
        if let Some(folder) = toggled
            && !self.expanded.remove(&folder)
        {
            self.open(&folder);
        }
        chosen.and_then(|folder| self.choose_folder(&folder))
    }

    /// The tree's rows from `folder` at `level` down, its open folders' subfolders under
    /// them, a level that cannot be read a row saying why.
    fn rows(&self, folder: &Path, level: usize, into: &mut Vec<Row>) {
        let listed = self.listed.get(folder);
        let open = self.expanded.contains(folder);
        let expanded = match listed {
            Some(Ok(names)) if names.is_empty() => None,
            _ => Some(open),
        };
        into.push(Row {
            path: folder.to_owned(),
            level,
            expanded,
            unreadable: None,
        });
        if !open {
            return;
        }
        match listed {
            Some(Ok(names)) => {
                for name in names {
                    self.rows(&folder.join(name), level + 1, into);
                }
            }
            Some(Err(why)) => into.push(Row {
                path: folder.join(".unreadable"),
                level: level + 1,
                expanded: None,
                unreadable: Some(why.clone()),
            }),
            None => {}
        }
    }
}

/// A row of the Folders tree.
struct Row {
    path: PathBuf,
    level: usize,
    expanded: Option<bool>,
    unreadable: Option<String>,
}

/// Whether the row `at` of a list whose rows are `ids` was chosen: clicked, or Return or
/// Space pressed on it; ↑ and ↓ on it move the focus along the list.
fn chose(ui: &egui::Ui, response: &egui::Response, ids: &[egui::Id], at: usize) -> bool {
    if !response.has_focus() {
        return response.clicked();
    }
    let pressed = |key| ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, key));
    if pressed(egui::Key::ArrowDown)
        && let Some(next) = ids.get(at + 1)
    {
        ui.memory_mut(|m| m.request_focus(*next));
    }
    if pressed(egui::Key::ArrowUp)
        && let Some(previous) = at.checked_sub(1).and_then(|at| ids.get(at))
    {
        ui.memory_mut(|m| m.request_focus(*previous));
    }
    response.clicked() || pressed(egui::Key::Enter) || pressed(egui::Key::Space)
}

/// A list's label on a line of its own, in `text_secondary`, as Places' is.
fn label_line(ui: &mut egui::Ui, label: &str) {
    let t = theme(ui.ctx());
    ui.horizontal(|ui| {
        ui.set_height(t.sizes.panel_line);
        ui.label(egui::RichText::new(label).color(t.colors.text_secondary));
    });
}
