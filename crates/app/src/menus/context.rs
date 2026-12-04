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

//! Context menus (decision 91; `docs/gui.md`, Context menus): where one opens ([`Place`])
//! and what its items act on ([`Target`]), the app's items in the places open to tools'
//! ([`APP_ITEMS`]) and those tools and utilities add, sorted by section and order
//! ([`context`]), and the menus that are the app's alone: a History step's, a job's row's,
//! the surround's, the Browser's and the Toolbar's; and the menu open as a popup, kept to
//! the photo it opened on ([`context_popup`]).

use std::path::{Path, PathBuf};

use apertrust_tools::{MenuEntry, MenuItem, Section};
use apertrust_ui::components::{BarOption, BrowserBarAction};
use apertrust_ui::i18n::Args;
use apertrust_ui::{Translator, popup, translator};
use eframe::egui::{self, Rect, os::OperatingSystem};

use super::bar::{
    BACKGROUND, COLOUR_LABEL, Lists, Menu, RATING, Role, Steps, action_item, drawn, item,
};
use super::chosen;
use super::toolbar::{action_menu, toolbar_items};
use crate::actions::{self, ActionId, Bound, Platforms, State};

/// A History step's menu (decision 91), the app's alone: Go to Step and Show Tool, then
/// the rewrites, Compress up to Here and Truncate after Here.
static STEP: Menu = Menu {
    title: "context-menu-step",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[item(ActionId::STEP_GO_TO), item(ActionId::STEP_SHOW_TOOL)],
        &[item(ActionId::STEP_COMPRESS), item(ActionId::STEP_TRUNCATE)],
    ],
};

/// A job's row's menu in the jobs window (decision 91), the app's alone: Cancel, then Show
/// in Folder and Copy Error, which only an ended or running job's facts allow.
static JOB: Menu = Menu {
    title: "context-menu-job",
    role: Role::Plain,
    on: Platforms::All,
    groups: &[
        &[item(ActionId::JOB_CANCEL)],
        &[
            item(ActionId::JOB_SHOW_IN_FOLDER),
            item(ActionId::JOB_COPY_ERROR),
        ],
    ],
};

/// Where a context menu opens (decision 91; `docs/gui.md`, Context menus): a place tools
/// add items to, or one of the app's alone.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    /// The photo, a thumbnail or a tool's ⋯: the app's items and the tools', by section and
    /// order.
    Open(apertrust_tools::Place),
    /// The Viewer's surround, round the photo: View › Background's items alone
    /// (`docs/gui.md`, The background).
    Surround,
    /// A History step's line: Go to Step, Show Tool, Compress up to Here and Truncate after
    /// Here, the app's alone (`docs/history.md`, The History tab).
    Step,
    /// The Browser's empty space, between and after its cells, all of it with no photos:
    /// Select All and Select None, then the browser bar's options ([`browser_items`]).
    Browser,
    /// A job's row in the jobs window: Cancel, Show in Folder and Copy Error, the app's alone
    /// (`docs/gui.md`, The jobs window).
    Job,
    /// The Toolbar, anywhere on it (decision 92): the toolbar menu, the app's alone
    /// ([`toolbar_items`]).
    Toolbar,
    /// The Tools panel's tab bar, on a tab's icon or its empty end, and the Tools panel's
    /// empty space under a tab's last tool (decision 96): Add Tool ▸ for now, the app's
    /// alone, listing the workspace's tools, which [`tab_bar`](super::panel::tab_bar) builds it
    /// from.
    TabBar,
}

/// What a context menu's items act on (decision 91).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Target {
    /// The active photo, with the point under the pointer in the photo's coordinates as
    /// pickers take them (`apertrust_tools::pick::Region::Point`, 0 to 1 across the photo
    /// as export renders it), none when the menu opens from the keys.
    Photo { point: Option<[f32; 2]> },
    /// A thumbnail's photo, which its menu selects as it opens: the selection, the active
    /// photo alone until several can be selected.
    Selection,
    /// The selection, from the batch bar in Select mode (decision 94): a thumbnail's menu's
    /// items as for several photos, however many are selected, each that cannot run drawn
    /// disabled rather than hidden, so the bar keeps its buttons ([`batch`]).
    Batch,
    /// The tool or utility whose ⋯ it is, by its id: only its own items join the menu.
    Tool(&'static str),
    /// The app itself, as the surround's items set its background and the Browser's its
    /// selection and layout.
    App,
    /// A History step, by its number, which names its menu to screen readers ("Step 3");
    /// its items act on it as `State::step` says they can.
    Step { number: usize },
    /// A job, by what its row's menu can do for it; its items act on it as `State::job`
    /// says they can.
    Job(actions::JobItems),
    /// The Toolbar, with the item its menu opened on, by its id in the workspace's list,
    /// which Customise Toolbar… starts selected; none on its empty areas (decision 92).
    Toolbar { item: Option<&'static str> },
}

/// The context menu at `place`, acting on `target`, hung from `anchor`, the point
/// right-clicked for a right-click (decision 91): the app's items there ([`APP_ITEMS`]) and
/// those tools and utilities add ([`added`]) together, by section and order, a line
/// wherever the section changes ([`built`]). The surround, the app's alone, holds View ›
/// Background's items, a History step's its own ([`STEP`]), a job's row its own ([`JOB`]),
/// and the Browser's empty space Select All, Select None and the browser bar's options
/// ([`browser_items`]), the Toolbar the toolbar menu ([`toolbar_items`]). Each item is its
/// action's, as the menu button's ([`shown`](super::bar::shown)); in the photo's, a thumbnail's
/// and a job's row's menus an item that cannot run is hidden, but in the first two shown
/// disabled while only the photo's not yet being live stops it, and no item shows its key
/// ([`pared`]). In ⋯ and a step's menu an item that cannot run is drawn disabled with its
/// tip, as in a pull-down. Its items' ids are their actions' ([`chosen`]).
pub fn context(
    ctx: &egui::Context,
    place: Place,
    target: &Target,
    bound: Bound<'_>,
    state: &State,
    anchor: Rect,
) -> popup::Request {
    let tools: Vec<_> = apertrust_tools::TOOLS
        .iter()
        .map(|tool| tool.definition())
        .collect();
    let added = match place {
        Place::Open(open) => added(open, target, &tools, apertrust_tools::utility::UTILITIES),
        Place::Surround
        | Place::Step
        | Place::Browser
        | Place::Job
        | Place::Toolbar
        | Place::TabBar => Vec::new(),
    };
    let (os, tr) = (ctx.os(), translator(ctx));
    // The rating's and the labels' items carry the person's notes.
    let steps = Steps {
        notes: apertrust_ui::components::rating_notes(ctx),
        ..Steps::default()
    };
    built(
        place,
        target,
        &added,
        bound,
        state,
        &steps,
        (os, &tr),
        anchor,
    )
}

/// Rating ▸'s actions in the photo's and a thumbnail's menus, as Photo › Rating holds them.
const RATING_ACTIONS: [&str; 7] = [
    ActionId::RATING[0].0,
    ActionId::RATING[1].0,
    ActionId::RATING[2].0,
    ActionId::RATING[3].0,
    ActionId::RATING[4].0,
    ActionId::RATING[5].0,
    ActionId::REJECT.0,
];

/// Colour Label ▸'s actions there, as Photo › Colour Label holds them.
const LABEL_ACTIONS: [&str; 6] = [
    ActionId::LABEL[0].0,
    ActionId::LABEL[1].0,
    ActionId::LABEL[2].0,
    ActionId::LABEL[3].0,
    ActionId::LABEL[4].0,
    ActionId::LABEL_CLEAR.0,
];

/// A rating's submenu at `place`, in Edit's section at `order` (decision 110), below a tool's
/// 200: the app's own global actions.
const fn rating_item(
    place: apertrust_tools::Place,
    order: u32,
    actions: &'static [&'static str],
    title: &'static str,
) -> MenuItem {
    MenuItem {
        place,
        section: Section::EDIT,
        order,
        entry: MenuEntry::Submenu { title, actions },
    }
}

/// The app's items in the places open to tools' (decision 91), declared as the tools'
/// are: the photo's and a thumbnail's Rating ▸ and Colour Label ▸ (decision 110), the
/// photo's Export… and Background ▸, View › Background's items as a submenu, a
/// thumbnail's Export…, and in a tool's ⋯ Reset, Copy Settings and Paste Settings, first,
/// as far as they apply to its tool ([`applies`]), each in Edit's section below order 200,
/// where a tool's own start. Copy Edit and Apply Edit join the photo's Edit section once
/// built, Show in Finder and Show in Folder once built; the photo's and a thumbnail's
/// Reset is History's. The app's are held to no other section's rule.
pub static APP_ITEMS: [MenuItem; 10] = [
    rating_item(
        apertrust_tools::Place::Photo,
        150,
        &RATING_ACTIONS,
        RATING.title,
    ),
    rating_item(
        apertrust_tools::Place::Photo,
        160,
        &LABEL_ACTIONS,
        COLOUR_LABEL.title,
    ),
    rating_item(
        apertrust_tools::Place::Thumbnail,
        150,
        &RATING_ACTIONS,
        RATING.title,
    ),
    rating_item(
        apertrust_tools::Place::Thumbnail,
        160,
        &LABEL_ACTIONS,
        COLOUR_LABEL.title,
    ),
    MenuItem {
        place: apertrust_tools::Place::Photo,
        section: Section::EXPORT,
        order: 100,
        entry: MenuEntry::Action(ActionId::EXPORT.0),
    },
    MenuItem {
        place: apertrust_tools::Place::Photo,
        section: Section::VIEW,
        order: 100,
        entry: MenuEntry::Submenu {
            title: BACKGROUND.title,
            actions: &[
                ActionId::BACKGROUND[0].0,
                ActionId::BACKGROUND[1].0,
                ActionId::BACKGROUND[2].0,
                ActionId::BACKGROUND[3].0,
                ActionId::BACKGROUND[4].0,
                ActionId::BACKGROUND[5].0,
            ],
        },
    },
    MenuItem {
        place: apertrust_tools::Place::Thumbnail,
        section: Section::EXPORT,
        order: 100,
        entry: MenuEntry::Action(ActionId::EXPORT.0),
    },
    MenuItem {
        place: apertrust_tools::Place::Options,
        section: Section::EDIT,
        order: 100,
        entry: MenuEntry::Action(ActionId::SECTION_RESET.0),
    },
    // Below 200, where a tool's own items in Edit's section start (decision 91).
    MenuItem {
        place: apertrust_tools::Place::Options,
        section: Section::EDIT,
        order: 110,
        entry: MenuEntry::Action(ActionId::SECTION_COPY_SETTINGS.0),
    },
    MenuItem {
        place: apertrust_tools::Place::Options,
        section: Section::EDIT,
        order: 120,
        entry: MenuEntry::Action(ActionId::SECTION_PASTE_SETTINGS.0),
    },
];

/// One item of a context menu with its actions by their registry ids, at its section and
/// order: an action alone, or a submenu's, under its title.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Added {
    pub(super) section: Section,
    pub(super) order: u32,
    /// A submenu's title, a message id; none for an action alone.
    pub(super) title: Option<&'static str>,
    pub(super) actions: Vec<String>,
}

impl Added {
    /// `item`, each of its actions' ids as `id` gives it.
    fn of(item: &MenuItem, id: &dyn Fn(&str) -> String) -> Added {
        let title = match item.entry {
            MenuEntry::Action(_) => None,
            MenuEntry::Submenu { title, .. } => Some(title),
        };
        Added {
            section: item.section,
            order: item.order,
            title,
            actions: item
                .entry
                .actions()
                .iter()
                .map(|action| id(action))
                .collect(),
        }
    }
}

/// Whether `id` is a tool's Show on photo action ([`actions::on_photo`]).
fn is_on_photo(bound: Bound<'_>, id: ActionId) -> bool {
    let action = bound.registry.action(id);
    action.is_some_and(|action| {
        matches!(
            action.emits,
            actions::Emit::Intent(actions::Intent::ShowOnPhoto(_))
        )
    })
}

/// The app's items at `place` for `target` ([`APP_ITEMS`]), those that apply to it
/// ([`applies`]).
pub(super) fn app_items(place: apertrust_tools::Place, target: &Target) -> Vec<Added> {
    let items = APP_ITEMS
        .iter()
        .filter(|item| item.place == place && applies(item, target));
    items
        .map(|item| Added::of(item, &|id| id.to_string()))
        .collect()
}

/// Whether the app's `item` applies to `target`: in a tool's ⋯, Reset where its header
/// has ↺, every processing tool's and some utilities', and Copy Settings and Paste
/// Settings on a processing tool alone, a utility holding none of the photo's settings;
/// anywhere else, always.
fn applies(item: &MenuItem, target: &Target) -> bool {
    let Target::Tool(tool) = *target else {
        return true;
    };
    let utility = apertrust_tools::utility::utility(tool);
    match item.entry {
        MenuEntry::Action(id) if id == ActionId::SECTION_RESET.0 => {
            utility.is_none_or(|utility| utility.tool.reset != apertrust_tools::Reset::None)
        }
        MenuEntry::Action(id)
            if id == ActionId::SECTION_COPY_SETTINGS.0
                || id == ActionId::SECTION_PASTE_SETTINGS.0 =>
        {
            utility.is_none()
        }
        _ => true,
    }
}

/// The items `tools` and `utilities` add to `place` for `target`, by their registry actions'
/// ids: a tool's action is `tool-<tool>-<action>`, a utility's its own. In ⋯ only its own
/// tool's join, with Show on Photo first in View's section for a tool that declares
/// controls on the photo (decision 124; [`actions::on_photo`]).
pub(super) fn added(
    place: apertrust_tools::Place,
    target: &Target,
    tools: &[&apertrust_tools::ProcessingDefinition],
    utilities: &[apertrust_tools::utility::UtilityDefinition],
) -> Vec<Added> {
    let joins = |id: &str| {
        place != apertrust_tools::Place::Options || matches!(target, Target::Tool(t) if *t == id)
    };
    let at = |items: &'static [MenuItem], id: &dyn Fn(&str) -> String| {
        let items = items.iter().filter(move |item| item.place == place);
        items.map(|item| Added::of(item, id)).collect::<Vec<_>>()
    };
    let on_photo = |tool: &apertrust_tools::ToolDefinition| {
        (place == apertrust_tools::Place::Options && tool.on_photo).then(|| Added {
            section: Section::VIEW,
            order: 100,
            title: None,
            actions: vec![actions::on_photo(tool.id).0.to_owned()],
        })
    };
    let tools = tools
        .iter()
        .filter(|tool| joins(tool.tool.id))
        .flat_map(|tool| {
            let own = at(tool.tool.menus, &|action| {
                actions::tool_action(tool.tool.id, action).0.to_owned()
            });
            on_photo(&tool.tool).into_iter().chain(own)
        });
    let utilities = (utilities.iter())
        .filter(|utility| joins(utility.tool.id))
        .flat_map(|utility| at(utility.tool.menus, &|action| action.to_string()));
    tools.chain(utilities).collect()
}

/// [`context`]'s menu with the app's items at `place` and `added`, sorted by section and
/// order, a line wherever the section changes. An action the registry does not declare is
/// left out, and in a thumbnail's menu one that acts on one photo alone while several are
/// selected ([`ONE_PHOTO`]); so is a submenu left with none.
#[expect(
    clippy::too_many_arguments,
    reason = "the menu's place, target and state"
)]
pub(super) fn built(
    place: Place,
    target: &Target,
    added: &[Added],
    bound: Bound<'_>,
    state: &State,
    steps: &Steps,
    (os, tr): (OperatingSystem, &Translator),
    anchor: Rect,
) -> popup::Request {
    if let Place::Browser | Place::Toolbar = place {
        let entries = match (place, target) {
            // An item's own menu first, where its action has one (decision 92).
            (Place::Toolbar, Target::Toolbar { item }) => {
                let own = item.and_then(action_menu).map(|menu| {
                    let lists = Lists::default();
                    let drawn = drawn(menu.own, os, bound, state, lists, steps, tr);
                    keyless(drawn.entries)
                });
                let mut entries = own.unwrap_or_default();
                if !entries.is_empty() {
                    entries.push(popup::Entry::Separator);
                }
                entries.extend(toolbar_items(bound, state, os, tr));
                entries
            }
            (Place::Toolbar, _) => toolbar_items(bound, state, os, tr),
            _ => browser_items(bound, state, os, tr),
        };
        return popup::Request::pull_down(anchor, name(place, target, tr), entries);
    }
    let Place::Open(open) = place else {
        let lists = Lists::default();
        let entries = match place {
            // What its job allows, the rest hidden, as the photo's menu hides them.
            Place::Job => {
                let job = match target {
                    Target::Job(job) => Some(*job),
                    _ => None,
                };
                let state = State { job, ..*state };
                pared(
                    drawn(&JOB, os, bound, &state, lists, steps, tr).entries,
                    false,
                )
            }
            // Its items list the workspace's tools, which [`tab_bar`] is handed.
            Place::TabBar => Vec::new(),
            _ => {
                let menu = match place {
                    Place::Step => &STEP,
                    _ => &BACKGROUND,
                };
                let mut entries = drawn(menu, os, bound, state, lists, steps, tr).entries;
                // A step's items say what they do, as ⋯'s do (decision 93).
                for entry in entries.iter_mut().filter(|_| place == Place::Step) {
                    if let popup::Entry::Item(item) = entry
                        && let Some(tip) = chosen(bound.registry, &item.id)
                            .and_then(|id| actions::options_tip(id, state))
                    {
                        item.tip = Some(tr.text(tip));
                    }
                }
                entries
            }
        };
        return popup::Request::pull_down(anchor, name(place, target, tr), entries);
    };
    let several = match target {
        Target::Selection => state.photos > 1,
        Target::Batch => true,
        Target::Photo { .. }
        | Target::Tool(_)
        | Target::App
        | Target::Step { .. }
        | Target::Job(_)
        | Target::Toolbar { .. } => false,
    };
    let options = open == apertrust_tools::Place::Options;
    let item = |id: &String| {
        let id = chosen(bound.registry, id).filter(|id| !(several && ONE_PHOTO.contains(id)))?;
        let mut item = action_item(id, bound, state, steps, os, tr)?;
        // In ⋯ a tool's Show on photo is named without the tool, its own (decision 124).
        if options && is_on_photo(bound, id) {
            item.text = tr.text("menu-show-on-photo");
        }
        // In ⋯ an item says what it does, as a pull-down's items do (decision 93).
        Some(match actions::options_tip(id, state).filter(|_| options) {
            Some(tip) => item.tip(tr.text(tip)),
            None => item,
        })
    };
    let all = app_items(open, target);
    let all = all.iter().chain(added).filter_map(|added| {
        let entry = match added.title {
            None => item(added.actions.first()?)?.into(),
            Some(title) => {
                let items = added.actions.iter().filter_map(item).map(Into::into);
                let items: Vec<popup::Entry> = items.collect();
                if items.is_empty() {
                    return None;
                }
                popup::Submenu::new(title, tr.text(title), items).into()
            }
        };
        Some((added.section, added.order, entry))
    });
    let mut items: Vec<(Section, u32, popup::Entry)> = all.collect();
    items.sort_by_key(|(section, order, _)| (*section, *order));
    let mut entries = Vec::new();
    let mut last = None;
    for (section, _, entry) in items {
        if last.is_some_and(|last| last != section) {
            entries.push(popup::Entry::Separator);
        }
        last = Some(section);
        entries.push(entry);
    }
    if *target == Target::Batch {
        entries = keyless(entries);
    } else if let apertrust_tools::Place::Photo | apertrust_tools::Place::Thumbnail = open {
        // A photo open for viewing only never takes what waits for it to go live.
        entries = pared(entries, state.waiting && !state.view_only);
    }
    popup::Request::pull_down(anchor, name(place, target, tr), entries)
}

/// The batch bar's entries in Select mode (decision 94; `docs/gui.md`, Touch mode's
/// layout): a thumbnail's menu as it is for several photos selected, the same items for the
/// same selection, Reset left out ([`ONE_PHOTO`]), each that cannot run drawn disabled with
/// no keys ([`Target::Batch`]).
pub(crate) fn batch(ctx: &egui::Context, bound: Bound<'_>, state: &State) -> Vec<popup::Entry> {
    let place = Place::Open(apertrust_tools::Place::Thumbnail);
    context(ctx, place, &Target::Batch, bound, state, Rect::NOTHING).entries
}

/// The Browser's own menu, on its empty space (decision 91): Select All and Select None,
/// a line, then the browser bar's options, built from the list the browser bar builds its
/// own from ([`BrowserBarAction::OPTIONS`]), so the two hold the same items: Show Labels,
/// then Position ▸. Each item is its registry action's, drawn disabled where it cannot
/// run, as the menu bar draws it: with no photos Show Labels rests, as View › Show Labels
/// does, where the browser bar's own menu keeps it. None shows its keys, as the browser
/// bar's and macOS's context menus show none.
fn browser_items(
    bound: Bound<'_>,
    state: &State,
    os: OperatingSystem,
    tr: &Translator,
) -> Vec<popup::Entry> {
    let steps = Steps::default();
    let item = |id: ActionId| {
        let item = action_item(id, bound, state, &steps, os, tr)?;
        Some(popup::Entry::Item(popup::Item {
            shortcut: None,
            ..item
        }))
    };
    let chosen = |action: &BrowserBarAction| chosen(bound.registry, action.id()).and_then(item);
    let mut entries: Vec<popup::Entry> = [ActionId::SELECT_ALL, ActionId::SELECT_NONE]
        .into_iter()
        .filter_map(item)
        .collect();
    entries.push(popup::Entry::Separator);
    entries.extend(
        BrowserBarAction::OPTIONS
            .iter()
            .filter_map(|option| match *option {
                BarOption::Choice(action) => chosen(&action),
                BarOption::Submenu { title, choices } => {
                    let items = choices.iter().filter_map(chosen).collect();
                    Some(popup::Submenu::new(title, tr.text(title), items).into())
                }
            }),
    );
    entries
}

/// `entries` with no keys, as context menus show none, a submenu's too.
fn keyless(entries: Vec<popup::Entry>) -> Vec<popup::Entry> {
    (entries.into_iter())
        .map(|entry| match entry {
            popup::Entry::Item(item) => popup::Entry::Item(popup::Item {
                shortcut: None,
                ..item
            }),
            popup::Entry::Submenu(submenu) => popup::Entry::Submenu(popup::Submenu {
                entries: keyless(submenu.entries),
                ..submenu
            }),
            other => other,
        })
        .collect()
}

/// The actions a thumbnail's menu hides while several photos are selected, since they act
/// on one photo alone (decision 91): Reset, whose `Command::Reset` resets the open photo
/// only, until resetting several is decided.
const ONE_PHOTO: [ActionId; 1] = [ActionId::RESET];

/// The item `chosen` in a thumbnail's menu, unless `selected` photos are several and it
/// acts on one alone: a menu opened on one photo can outlast a selection grown while it was
/// open, and its stale Reset must not run.
pub(crate) fn chosen_on_thumbnail(chosen: ActionId, selected: usize) -> Option<ActionId> {
    (selected <= 1 || !ONE_PHOTO.contains(&chosen)).then_some(chosen)
}

/// What screen readers call the menu at `place`: the surround's is Background, as View ›
/// Background's submenu is; the Browser's empty space's Browser, as its list is; ⋯'s its
/// tool's or utility's options, as its button is; a History step's the step by its number,
/// "Step 3"; a job's row's Job; the Toolbar's Toolbar, as the panel is; the tab bar's the
/// Tools panel's tabs, as their list is.
pub(super) fn name(place: Place, target: &Target, tr: &Translator) -> String {
    match (place, target) {
        (Place::Surround, _) => tr.text(BACKGROUND.title),
        (Place::Browser, _) => tr.text("browser"),
        // An item's own menu is named for it, as its submenu under » is.
        (Place::Toolbar, Target::Toolbar { item: Some(item) }) if action_menu(item).is_some() => {
            action_menu(item).map_or_default(|menu| tr.text(menu.folded.title))
        }
        (Place::Toolbar, _) => tr.text("toolbar"),
        (Place::Step, target) => {
            let mut args = Args::new();
            if let Target::Step { number } = target {
                args.set("number", *number);
            }
            tr.text_with(STEP.title, Some(&args))
        }
        (Place::Job, _) => tr.text(JOB.title),
        (Place::TabBar, _) => tr.text("tools-panel-tabs"),
        (Place::Open(apertrust_tools::Place::Photo), _) => tr.text("context-menu-photo"),
        (Place::Open(apertrust_tools::Place::Thumbnail), _) => tr.text("context-menu-thumbnail"),
        (Place::Open(apertrust_tools::Place::Options), target) => {
            let tool = match target {
                Target::Tool(id) => crate::tool_panel::tool_title(tr, id),
                _ => String::new(),
            };
            let mut args = Args::new();
            args.set("section", tool);
            tr.text_with("section-options", Some(&args))
        }
    }
}

/// `entries` as the photo's and a thumbnail's menus show them (decision 91), as macOS's
/// context menus do: with no keys, and an item that cannot run hidden, unless the photo
/// `waits` to become live and nothing else stops it, no tip saying why
/// ([`actions::why_unavailable`]), when it is shown disabled, since it runs in a moment. A
/// submenu left with nothing is hidden too, and lines left at an end or beside another go.
pub(super) fn pared(entries: Vec<popup::Entry>, waits: bool) -> Vec<popup::Entry> {
    let mut kept = Vec::new();
    for entry in entries {
        let entry = match entry {
            popup::Entry::Item(item) if !item.enabled && (!waits || item.tip.is_some()) => {
                continue;
            }
            popup::Entry::Item(item) => popup::Entry::Item(popup::Item {
                shortcut: None,
                ..item
            }),
            popup::Entry::Submenu(submenu) => {
                let entries = pared(submenu.entries, waits);
                if entries.iter().all(|e| matches!(e, popup::Entry::Separator)) {
                    continue;
                }
                popup::Entry::Submenu(popup::Submenu { entries, ..submenu })
            }
            popup::Entry::Separator => {
                if matches!(kept.last(), None | Some(popup::Entry::Separator)) {
                    continue;
                }
                popup::Entry::Separator
            }
            heading @ popup::Entry::Heading(_) => heading,
        };
        kept.push(entry);
    }
    if matches!(kept.last(), Some(popup::Entry::Separator)) {
        kept.pop();
    }
    kept
}

/// What a context menu opened with: its place and target, where it hangs from, and the
/// control the focus goes back to as it closes, if not what had it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Opened {
    pub(crate) place: Place,
    pub(crate) target: Target,
    pub(crate) anchor: egui::Rect,
    pub(crate) opener: Option<egui::Id>,
}

/// The context menu `opened` this frame, if any, as the popup `id`, built from `bound`'s
/// actions and keys and `state` (`menus::context`), and the action of the item chosen in
/// it.
///
/// The photo's, a thumbnail's and a History step's act on the photo asked for as they open,
/// `photo`, opening or open (decision 91): while one is open another photo can become
/// active, by a drop, Open… or an open asked for earlier, and the menu then closes with
/// nothing chosen, so it never acts on a photo other than its own. The Mac's native menu is
/// modal, so nothing changes while it is open, but it answers after it closes: its choice
/// is dropped when another photo became active meanwhile.
///
/// One opened while its photo waits to go live (decision 91), as a thumbnail's does on a
/// photo it has just made active, shows the items that wait disabled; once the photo is
/// live it is built again in place of itself, at the same anchor with the same opener, so
/// they are enabled without the menu reopening. The Mac's native menu cannot be: it is
/// modal, and shows what it was opened with until it closes.
///
/// The menu is drawn here while it is open, before its answer is read: a drawn menu
/// (Windows, Linux) answers as it is drawn, and its answer lasts only that frame, so a read
/// before the frame's later `popup::show` would miss it. The Mac's native menu answers
/// between frames.
pub(crate) fn context_popup(
    ctx: &egui::Context,
    id: egui::Id,
    opened: Option<Opened>,
    bound: actions::Bound<'_>,
    state: &State,
    photo: Option<&Path>,
) -> Option<ActionId> {
    let waiting = id.with("waiting");
    let own = id.with("photo");
    let open = |opened: &Opened| {
        let request = context(
            ctx,
            opened.place,
            &opened.target,
            bound,
            state,
            opened.anchor,
        );
        let request = match opened.opener {
            Some(opener) => request.opened_by(opener),
            None => request,
        };
        popup::open(ctx, id, request);
    };
    if let Some(opened) = opened {
        open(&opened);
        ctx.data_mut(|d| {
            if state.waiting {
                d.insert_temp(waiting, opened);
            } else {
                d.remove::<Opened>(waiting);
            }
            if let Place::Open(_) | Place::Step = opened.place {
                d.insert_temp(own, photo.map(Path::to_path_buf));
            } else {
                d.remove::<Option<PathBuf>>(own);
            }
        });
    } else if let Some(asked) = ctx.data(|d| d.get_temp::<Option<PathBuf>>(own))
        && popup::is_open(ctx, id)
        && asked.as_deref() != photo
    {
        popup::dismiss(ctx, id);
        ctx.data_mut(|d| d.remove::<Opened>(waiting));
    }
    if opened.is_none()
        && let Some(opened) = ctx.data(|d| d.get_temp::<Opened>(waiting))
    {
        if !popup::is_drawn(ctx, id) {
            ctx.data_mut(|d| d.remove::<Opened>(waiting));
        } else if !state.waiting {
            open(&opened);
            ctx.data_mut(|d| d.remove::<Opened>(waiting));
        }
    }
    if popup::is_open(ctx, id) {
        popup::show(ctx);
    }
    let answer = popup::answer(ctx, id)?;
    // The photo it was for, kept until its answer is read: the Mac's native menu answers
    // after it has closed, and its choice is taken only for the photo it opened on.
    let own = ctx.data_mut(|d| d.remove_temp::<Option<PathBuf>>(own));
    if own.is_some_and(|own| own.as_deref() != photo) {
        return None;
    }
    match answer {
        popup::Answer::Chosen(chosen) => super::chosen(bound.registry, &chosen),
        popup::Answer::Dismissed => None,
    }
}

#[cfg(test)]
mod tests;
