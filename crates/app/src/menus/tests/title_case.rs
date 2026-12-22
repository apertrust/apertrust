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

//! English menu items are in title case (`docs/gui.md`, The menu bar, Translation): the
//! walk below reads every menu the app builds in British and American English, the words
//! only menus show besides, and fails on one in sentence case.

use apertrust_ui::{Locale, Translator, popup};
use eframe::egui::{self, Rect, os::OperatingSystem};

use crate::actions::{self, Keymap, State};
use crate::menus::bar::{Entry, Lists, Menu, Steps, WorkspaceItem, groups, menus, request};
use crate::menus::toolbar::{
    ACTION_LISTS, add_entry, customise, guides_folded, guides_list, list_entries, overlays_list,
};
use crate::menus::{
    AddTool, Place, TabItem, Target, add_tool, context, layout_items, options, tools_panel,
};
use crate::testing::actions::{bound, registry};
use crate::testing::menus::{PLATFORMS, everything};

/// Words that stay lower case inside an item (`docs/gui.md`, The menu bar, Translation): Apple's
/// rule, articles, coordinating conjunctions and prepositions of four letters or fewer, listed
/// out.
const SMALL: [&str; 32] = [
    "a", "an", "the", "and", "but", "or", "nor", "as", "at", "by", "for", "in", "of", "on", "per",
    "to", "via", "from", "into", "onto", "over", "up", "upon", "down", "off", "out", "past",
    "near", "like", "than", "till", "with",
];

/// Words that keep their own spelling in an item: a brand's.
const KEPT: [&str; 1] = ["macOS"];

/// Why `text` is not in title case, or none where it is: every word starts with a capital
/// but the small words, which stay lower case but first and last. A word with no letter
/// (a key, a number, ▸, …) has no case; a hyphenated word is read by its parts.
fn sentence_case(text: &str) -> Option<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let last = words.len().saturating_sub(1);
    for (at, word) in words.iter().enumerate() {
        if KEPT.contains(word) {
            continue;
        }
        for part in word.split('-') {
            let bare = part.trim_matches(|c: char| !c.is_alphanumeric());
            let Some(first) = bare.chars().next().filter(|c| c.is_alphabetic()) else {
                continue;
            };
            let small = SMALL.contains(&bare.to_lowercase().as_str()) && at != 0 && at != last;
            if first.is_uppercase() == small {
                let want = if small { "lower" } else { "upper" };
                return Some(format!("\"{bare}\" should start in {want} case"));
            }
        }
    }
    None
}

#[test]
fn the_checker_reads_title_case() {
    for good in [
        "Move Tool to Tab",
        "Zoom to Fit",
        "Zoom to 100%",
        "Copy Edit",
        "Export…",
        "Bring All to Front",
        "Apply Edit to 12 Photos",
        "To Fit",
        "Mid-Tones",
        "Open in macOS",
        "Select — 100%",
        "Remove from Toolbar",
        "Compress up to Here",
        "Truncate After Here",
    ] {
        assert_eq!(sentence_case(good), None, "{good}");
    }
    for bad in [
        "Copy edit",
        "Move Tool To Tab",
        "tools panel tab 1",
        "Zoom to fit",
        "Save as",
        "Remove From Toolbar",
        "Compress Up to Here",
    ] {
        assert!(sentence_case(bad).is_some(), "{bad}");
    }
}

/// Every item and submenu title in `entries`, with where it is.
fn walk(entries: &[popup::Entry], menu: &str, words: &mut Vec<(String, String)>) {
    for entry in entries {
        match entry {
            popup::Entry::Item(item) => words.push((menu.to_owned(), item.text.clone())),
            popup::Entry::Submenu(submenu) => {
                words.push((menu.to_owned(), submenu.text.clone()));
                walk(&submenu.entries, menu, words);
            }
            popup::Entry::Separator | popup::Entry::Heading(_) | popup::Entry::Group(_) => {}
        }
    }
}

/// The items macOS performs but Apertrust names in `menu`, its submenus' too: Hide
/// Apertrust, Bring All to Front and the rest, as native menus show them.
fn system_items(menu: &'static Menu, tr: &Translator, words: &mut Vec<popup::Entry>) {
    for entry in groups(menu, OperatingSystem::Mac).into_iter().flatten() {
        match entry {
            Entry::System(system) => {
                words.push(popup::Item::new("system", tr.text(system.message())).into());
            }
            Entry::Submenu(inner) => system_items(inner, tr, words),
            Entry::Action(..) | Entry::Recents | Entry::Workspaces | Entry::PanelTabs => {}
        }
    }
}

/// Names that menus put into their items, which keep their own spelling: the workspaces'
/// and the tabs'. A tool's title is in title case itself (decision 162), so it needs none.
fn names(tr: &Translator) -> Vec<String> {
    let mut names: Vec<String> = Vec::new();
    names.extend(crate::workspaces::builtin_ids().map(|id| tr.text(&format!("workspace-{id}"))));
    names.extend(builtin_tab_names(tr));
    names
}

/// The names of the tabs of each built-in workspace, as View › Tools Panel Tab lists them.
fn builtin_tab_names(tr: &Translator) -> Vec<String> {
    let workspaces = crate::workspaces::Workspaces::builtin();
    let mut names = Vec::new();
    for id in crate::workspaces::builtin_ids() {
        for tab in workspaces.open(id).0.tabs() {
            match &tab.title {
                crate::workspaces::Title::Message(message) => names.push(tr.text(message)),
                crate::workspaces::Title::Own(title) => names.push(title.clone()),
            }
        }
    }
    names
}

/// What the walk builds menus with on one platform in one language, and the words found.
struct Walk<'a> {
    ctx: egui::Context,
    os: OperatingSystem,
    bound: crate::actions::Bound<'a>,
    state: State,
    tr: &'a Translator,
    workspaces: &'a [WorkspaceItem],
    tabs: &'a [String],
    words: Vec<(String, String)>,
}

impl Walk<'_> {
    /// `entries`' words, found in `menu`.
    fn add(&mut self, menu: &str, entries: &[popup::Entry]) {
        walk(
            entries,
            &format!("{menu} on {:?}", self.os),
            &mut self.words,
        );
    }

    /// The menu bar: its titles, its items as each platform draws them and macOS's own.
    fn bar(&mut self) {
        let lists = Lists {
            recents: &[],
            workspaces: self.workspaces,
            tabs: self.tabs,
        };
        let steps = Steps::default();
        let bar = request(
            &self.ctx,
            self.bound,
            &self.state,
            lists,
            &steps,
            Rect::NOTHING,
        );
        self.add("the menu bar", &bar.entries);
        let titles: Vec<popup::Entry> = menus(self.os)
            .map(|menu| popup::Item::new("title", self.tr.text(menu.title).replace('&', "")).into())
            .collect();
        self.add("the menu bar's titles", &titles);
        let mut system = Vec::new();
        for menu in menus(OperatingSystem::Mac) {
            system_items(menu, self.tr, &mut system);
        }
        self.add("macOS's items", &system);
    }

    /// The photo's, a thumbnail's and the other context menus, and every tool's ⋯.
    fn context_menus(&mut self) {
        let state = self.state;
        let photo = (
            Place::Open(apertrust_tools::Place::Photo),
            Target::Photo { point: None },
        );
        let thumbnail = Place::Open(apertrust_tools::Place::Thumbnail);
        let job = actions::JobItems {
            cancel: true,
            show: true,
            copy: true,
        };
        let step = actions::Stepping {
            end: false,
            tool: true,
            truncate: true,
        };
        let stepping = State {
            step: Some(step),
            ..state
        };
        let jobbing = State {
            job: Some(job),
            ..state
        };
        let toolbar = Target::Toolbar { item: None };
        let places = [
            ("the photo's menu", photo.0, photo.1, state),
            ("a thumbnail's menu", thumbnail, Target::Selection, state),
            ("the batch bar", thumbnail, Target::Batch, state),
            ("the surround's menu", Place::Surround, Target::App, state),
            (
                "a step's menu",
                Place::Step,
                Target::Step { number: 3 },
                stepping,
            ),
            ("a job's menu", Place::Job, Target::Job(job), jobbing),
            ("the Browser's menu", Place::Browser, Target::App, state),
            ("the Toolbar's menu", Place::Toolbar, toolbar, state),
            ("the tab bar's menu", Place::TabBar, Target::App, state),
        ];
        for (menu, place, target, state) in places {
            let request = context(&self.ctx, place, &target, self.bound, &state, Rect::NOTHING);
            self.add(menu, &request.entries);
        }
        let tools = apertrust_tools::TOOLS
            .iter()
            .map(|t| t.definition().tool.id);
        let utilities = apertrust_tools::utility::UTILITIES
            .iter()
            .map(|u| u.tool.id);
        for tool in tools.chain(utilities) {
            let entries = options(&self.ctx, tool, self.bound, &state);
            self.add(&format!("{tool}'s ⋯"), &entries);
        }
    }

    /// The Tools panel's ⋮, a tool's layout items and Add Tool.
    fn tools_panel(&mut self) {
        let tabs = [TabItem {
            name: "Develop".into(),
            enabled: true,
        }];
        for (hidden, pinned) in [(false, false), (false, true), (true, false)] {
            let placing = actions::Placing {
                hidden,
                pinned,
                up: false,
                down: false,
                removable: true,
                tabs: [true; 12],
                show: true,
            };
            let state = State {
                section: Some(placing),
                ..self.state
            };
            let entries = layout_items(&self.ctx, "exposure", self.bound, &state, &tabs);
            self.add("a tool's layout items", &entries);
        }
        let entries = tools_panel(
            &self.ctx,
            self.bound,
            &self.state,
            None,
            self.workspaces,
            None,
        );
        self.add("the Tools panel's ⋮", &entries);
        let nothing = add_tool(&self.ctx, 0, &[]);
        self.add("Add Tool", &[nothing]);
        let listed = [AddTool {
            tool: "exposure",
            name: "Zz Tool".into(),
            place: "Zz".into(),
        }];
        let listed = add_tool(&self.ctx, 0, &listed);
        self.add("Add Tool", &[listed]);
    }

    /// The customise menu, Add ▸ and the lists beside the Toolbar's and the viewer bar's actions.
    fn toolbar(&mut self) {
        let (os, bound, tr, state) = (self.os, self.bound, self.tr, self.state);
        let customising = State {
            toolbar_place: Some((0, 0)),
            ..state
        };
        let menu = customise(bound, &customising, os, tr, &[], Rect::NOTHING);
        self.add("the customise menu", &menu.entries);
        self.add("Add", &[add_entry(tr, &[])]);
        self.add("Overlays", &overlays_list(bound, &state, os, tr).0);
        self.add("Guides", &guides_list(os, bound, &state, tr).0);
        self.add("Guides under »", &guides_folded(os, bound, &state, tr).0);
        for list in &ACTION_LISTS {
            self.add(
                "an action's list",
                &list_entries(list, os, bound, &state, tr),
            );
        }
    }
}

/// Every menu's words in `locale`, each with the menu it is in.
fn every_menu_word(locale: Locale) -> Vec<(String, String)> {
    let tr = Translator::new(locale);
    let workspaces: Vec<WorkspaceItem> = crate::workspaces::builtin_ids()
        .map(|id| WorkspaceItem {
            id: actions::workspace(id),
            words: tr.text(&format!("workspace-{id}")),
            tip: None,
        })
        .collect();
    let tabs = builtin_tab_names(&tr);
    let mut words = Vec::new();
    for os in PLATFORMS {
        let ctx = egui::Context::default();
        ctx.set_os(os);
        apertrust_ui::set_locale(&ctx, locale);
        let keymap = Keymap::defaults(registry(), os);
        let mut found = Walk {
            ctx,
            os,
            bound: bound(&keymap),
            state: everything(),
            tr: &tr,
            workspaces: &workspaces,
            tabs: &tabs,
            words: Vec::new(),
        };
        found.bar();
        found.context_menus();
        found.tools_panel();
        found.toolbar();
        words.extend(found.words);
    }
    words
}

#[test]
fn every_english_menu_item_is_in_title_case() {
    let mut found = Vec::new();
    for locale in [Locale::EnGb, Locale::EnUs] {
        let tr = Translator::new(locale);
        let names = names(&tr);
        for (menu, text) in every_menu_word(locale) {
            if names.contains(&text) {
                continue;
            }
            if let Some(why) = sentence_case(&text) {
                found.push(format!("{} {menu}: \"{text}\": {why}", locale.id()));
            }
        }
    }
    found.sort();
    found.dedup();
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// The messages the other popup menus build their items from, which no walk above reaches:
/// the metadata's and the information's, Collections', a style's and its ⋯'s, a preset's, the
/// customise dialog's, the grid cell's, the viewer bar's zoom list, the Tools panel's tab
/// menu and More's. A new one goes here; its words are read with
/// [`Translator::menu_text`].
const OTHER_MENU_MESSAGES: [&str; 44] = [
    "info-copy-information",
    "info-show-in-metadata",
    "metadata-copy-information",
    "metadata-copy-coordinates",
    "metadata-clear-fields",
    "metadata-select-editable",
    "metadata-try-again",
    "collections-open-this-folder",
    "collections-recents-none",
    "collections-try-again",
    "collections-locate",
    "collections-remove",
    "collections-open-row",
    "action-new-library",
    "action-open-folder",
    "action-open",
    "action-clear-recent",
    "styles-clear",
    "styles-apply",
    "styles-rename",
    "styles-delete",
    "styles-copy",
    "styles-mode",
    "styles-mode-append",
    "styles-mode-replace",
    "styles-import",
    "styles-export",
    "presets-save",
    "customise-workspace-new",
    "customise-workspace-duplicate",
    "customise-workspace-rename",
    "customise-workspace-delete",
    "customise-workspace-import",
    "customise-workspace-export",
    "grid-cell-clear-labels",
    "photo-zoom-small",
    "photo-zoom-fit",
    "photo-zoom-fill",
    "photo-zoom-in",
    "photo-zoom-out",
    "panel-show-tab-names",
    "menu-show-all-controls",
    "settings-reset",
    "action-help",
];

/// A tool's title is a name and is in title case in English (decision 162), the tools' and the
/// utilities' alike.
#[test]
fn every_tool_title_is_in_title_case() {
    let mut found = Vec::new();
    for locale in [Locale::EnGb, Locale::EnUs] {
        let tr = Translator::new(locale);
        let tools = apertrust_tools::TOOLS
            .iter()
            .map(|t| t.definition().tool.id);
        let utilities = apertrust_tools::utility::UTILITIES
            .iter()
            .map(|u| u.tool.id);
        for id in tools.chain(utilities) {
            let title = crate::tool_panel::tool_title(&tr, id);
            if let Some(why) = sentence_case(&title) {
                found.push(format!("{} {id}: \"{title}\": {why}", locale.id()));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

#[test]
fn every_other_popup_menu_item_is_in_title_case() {
    let mut found = Vec::new();
    for locale in [Locale::EnGb, Locale::EnUs] {
        let tr = Translator::new(locale);
        for id in OTHER_MENU_MESSAGES {
            let text = tr.menu_text(id);
            if let Some(why) = sentence_case(&text) {
                found.push(format!("{} {id}: \"{text}\": {why}", locale.id()));
            }
        }
    }
    assert!(found.is_empty(), "{}", found.join("\n"));
}

/// What » holds for a Toolbar button is its action's menu words ([`Translator::menu_text`]),
/// so every item a person can place says them in title case in English, the Toolbar's own
/// sentence-case words only under its icons.
#[test]
fn every_placeable_toolbar_item_is_in_title_case_under_more() {
    let mut found = Vec::new();
    for locale in [Locale::EnGb, Locale::EnUs] {
        let tr = Translator::new(locale);
        for placed in crate::toolbar::set() {
            let Some(message) = placed
                .words
                .filter(|_| placed.kind != crate::toolbar::Kind::Part)
            else {
                continue;
            };
            let text = tr.menu_text(message);
            if let Some(why) = sentence_case(&text) {
                found.push(format!("{} {}: \"{text}\": {why}", locale.id(), placed.id));
            }
        }
    }
    found.sort();
    assert!(found.is_empty(), "{}", found.join("\n"));
}
