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

use super::*;

use std::time::{Duration, Instant};

use apertrust_ui::Translator;
use apertrust_ui::i18n::Locale;

use crate::testing::settings::Folder;

/// The Complete workspace's tabs and their tools as decision 38 records them, top to
/// bottom, by tool id, those still to build included: Adjust in editing order, with the
/// edit's tone mapper, one of AgX, Sigmoid and Filmic RGB, at its place, and Tones left out,
/// which Complete hides; Raw in processing order. The Photos tab
/// holds Collections, pinned ([`DEFAULT_PINNED`]), then Metadata, Styles and the Export
/// tool, its last (decisions 73, 90 and 106); History its section alone.
const DECISION_38: [(&str, &[&str]); 7] = [
    ("photos", &["collections", "metadata", "styles", "export"]),
    (
        "adjust",
        &[
            "white_balance",
            "colour_calibration",
            "exposure",
            "dynamic_range",
            "sigmoid",
            "filmicrgb",
            "tone_equalizer",
            "bilat",
            "haze_removal",
            "levels",
            "curves",
            "colour_balance",
            "colour_equalizer",
            "primaries",
        ],
    ),
    (
        "detail",
        &["denoiseprofile", "sharpen", "diffuse", "retouch"],
    ),
    (
        "geometry",
        &[
            "rotate_and_perspective",
            "crop",
            "orientation",
            "lens_correction",
            "cacorrectrgb",
        ],
    ),
    ("effects", &["vignetting", "grain", "soften", "bloom"]),
    (
        "raw",
        &[
            "raw_black_white_point",
            "highlight_reconstruction",
            "demosaic",
            "input_colour_profile",
            "output_colour_profile",
        ],
    ),
    ("history", &["history"]),
];

/// The Essentials workspace's tabs and their tools: Complete's tabs but Raw, the tools a
/// proper edit needs, planned ones left out until they are built.
const ESSENTIALS_TABS: [(&str, &[&str]); 6] = [
    ("photos", &["collections", "metadata", "styles", "export"]),
    (
        "adjust",
        &[
            "white_balance",
            "exposure",
            "dynamic_range",
            "tones",
            "haze_removal",
            "levels",
            "curves",
            "colour_balance",
            "colour_equalizer",
        ],
    ),
    ("detail", &[]),
    (
        "geometry",
        &[
            "rotate_and_perspective",
            "crop",
            "orientation",
            "lens_correction",
        ],
    ),
    ("effects", &["vignetting", "grain"]),
    ("history", &["history"]),
];

/// The one order the built-in workspaces show their tools in, tab by tab, planned tools
/// included at their places: Adjust runs light first, then range and contrast, then fine
/// tone, then colour; Detail denoises before it sharpens; Geometry straightens, then frames,
/// then holds the tools set once, Orientation and Lens Correction.
/// Each workspace shows a subset of it (Complete hides Tones), so neither can list two
/// tools the other lists the other way round.
const SHARED_ORDER: [(&str, &[&str]); 7] = [
    ("photos", &["collections", "metadata", "styles", "export"]),
    (
        "adjust",
        &[
            "white_balance",
            "colour_calibration",
            "exposure",
            "dynamic_range",
            "tones",
            "tone_equalizer",
            "haze_removal",
            "levels",
            "curves",
            "colour_balance",
            "colour_equalizer",
            "primaries",
        ],
    ),
    ("detail", &["denoiseprofile", "sharpen"]),
    (
        "geometry",
        &[
            "rotate_and_perspective",
            "crop",
            "orientation",
            "lens_correction",
        ],
    ),
    ("effects", &["vignetting", "grain", "soften"]),
    (
        "raw",
        &[
            "raw_black_white_point",
            "highlight_reconstruction",
            "demosaic",
            "input_colour_profile",
            "output_colour_profile",
        ],
    ),
    ("history", &["history"]),
];

/// The tabs that pin Scopes over their tools: the five editing tabs, as darktable's
/// histogram sits over its groups.
const SCOPES_PINNED: [&str; 5] = ["adjust", "detail", "geometry", "effects", "raw"];

/// The Essentials workspace's pinned tools by tab: Collections over the Photos tab's tools,
/// Scopes over its four editing tabs'.
const ESSENTIALS_PINNED: [(&str, &[&str]); 5] = [
    ("photos", &[COLLECTIONS]),
    ("adjust", &[SCOPES]),
    ("detail", &[SCOPES]),
    ("geometry", &[SCOPES]),
    ("effects", &[SCOPES]),
];

/// The Complete workspace's pinned tools by tab: Collections over the Photos tab's tools
/// (decision 73), Scopes over the editing tabs' ([`SCOPES_PINNED`]).
const DEFAULT_PINNED: [(&str, &[&str]); 6] = [
    ("photos", &[COLLECTIONS]),
    ("adjust", &[SCOPES]),
    ("detail", &[SCOPES]),
    ("geometry", &[SCOPES]),
    ("effects", &[SCOPES]),
    ("raw", &[SCOPES]),
];

/// Collections' id.
const COLLECTIONS: &str = crate::collections::ID;
/// The tools the Complete workspace places in no tab, so in its Hidden tab, processing
/// tools first: Tones, which it hides, and the Info tool, which no built-in workspace
/// places.
const HIDDEN_BY_DEFAULT: [&str; 2] = ["tones", crate::info::ID];

fn default_layout() -> Layout {
    Layout::defaults(COMPLETE).expect("built in")
}

/// Holds the built-in workspace `layout` to `recorded`, its decision's tabs and their
/// tools: its tabs in order, each listing the built tools recorded for it in their order
/// and no other, the tools `pinned` lists pinned in its tabs alone, each tool recorded in
/// one tab only; a whole file in the model's format, with no `seen`, nothing hidden, and
/// no name nor any tab's title, which the interface takes from Fluent.
fn holds_to(layout: &Layout, recorded: &[(&str, &[&str])], pinned: &[(&str, &[&str])]) {
    assert_eq!(layout.version, VERSION);
    assert_eq!(layout.name, None, "a built-in's name is Fluent's");
    assert!(layout.seen.is_empty());
    assert!(layout.hidden.is_empty());
    let ids: Vec<&str> = layout.tabs.iter().map(|tab| tab.id.as_str()).collect();
    let recorded_ids: Vec<&str> = recorded.iter().map(|(id, _)| *id).collect();
    assert_eq!(ids, recorded_ids);
    let known = known();
    for (id, tools) in recorded {
        let expected: Vec<&str> = tools
            .iter()
            .copied()
            .filter(|t| known.contains(t))
            .collect();
        let order: Vec<&str> = layout.order[*id].iter().map(String::as_str).collect();
        assert_eq!(order, expected, "{id}");
        let kept = layout.pinned.get(*id).cloned().unwrap_or_default();
        assert_eq!(kept, pinned_in(pinned, id), "{id}");
    }
    let mut placed: Vec<&str> = recorded
        .iter()
        .flat_map(|(_, t)| t.iter().copied())
        .collect();
    let count = placed.len();
    placed.sort_unstable();
    placed.dedup();
    assert_eq!(placed.len(), count, "a tool placed twice");
    for tab in &layout.tabs {
        assert_eq!(
            tab.title, None,
            "{}: a built-in tab's title is Fluent's",
            tab.id
        );
    }
}

/// The tools `pinned` pins in the tab `id`, none where it names no such tab.
fn pinned_in<'a>(pinned: &[(&str, &'a [&'a str])], id: &str) -> &'a [&'a str] {
    pinned
        .iter()
        .find(|(tab, _)| *tab == id)
        .map_or(&[], |(_, tools)| tools)
}

/// Holds the built-in workspace `layout` to the build: every tool and icon it names exists,
/// each tab's title is a message in every language, and the layout it shows holds the
/// invariants, with no warning. The layout shown.
fn names_only_what_exists(layout: &Layout) -> Shown {
    let known = known();
    for tab in &layout.tabs {
        let lists = [&layout.pinned, &layout.order];
        for tool in lists
            .iter()
            .flat_map(|l| l.get(&tab.id).into_iter().flatten())
        {
            assert!(known.contains(&tool.as_str()), "{}: no tool {tool}", tab.id);
        }
        let name = tab
            .icon
            .as_deref()
            .unwrap_or_else(|| panic!("{}: no icon", tab.id));
        assert!(icon(name).is_some(), "{}: no icon {name}", tab.id);
        for locale in Locale::ALL {
            let words = Translator::new(locale);
            assert!(
                words.has(&format!("tab-{}", tab.id)),
                "{locale:?}: {}",
                tab.id
            );
        }
    }
    let (shown, warnings) = resolve(layout, &[layout], &known);
    assert!(warnings.is_empty(), "{warnings:?}");
    holds_the_invariants(&shown, &known);
    shown
}

/// Holds `shown` to placing every tool of the Tools panel but those the Complete workspace
/// places in no tab ([`HIDDEN_BY_DEFAULT`]), which it hides: Scopes in each tab of `pinned`,
/// every other tool in one tab.
fn places_every_tool(shown: &Shown, pinned: &[&str]) {
    assert_eq!(shown.hidden, HIDDEN_BY_DEFAULT);
    for tool in known()
        .into_iter()
        .filter(|t| !HIDDEN_BY_DEFAULT.contains(t))
    {
        let tabs = shown.tabs.iter().filter(|tab| tab.holds(tool)).count();
        let expected = if tool == SCOPES { pinned.len() } else { 1 };
        assert_eq!(tabs, expected, "{tool} in {tabs} tabs");
    }
}

/// Holds `shown` to decision 96's invariants for the tools `known` lists: each tab's tools
/// once, `pinned` and `order` sharing none; every tool in a tab shown or hidden, never
/// both; Export in a tab; nothing but `known`'s tools anywhere; at most twelve tabs.
fn holds_the_invariants(shown: &Shown, known: &[&str]) {
    assert!(shown.tabs.len() <= MOST_TABS);
    for tab in &shown.tabs {
        let tools: Vec<&str> = tab.tools().collect();
        let mut once = tools.clone();
        once.sort_unstable();
        once.dedup();
        assert_eq!(
            once.len(),
            tools.len(),
            "{}: a tool twice in {tools:?}",
            tab.id
        );
        for tool in tools {
            assert!(known.contains(&tool), "{}: {tool} is no tool", tab.id);
        }
    }
    for tool in known {
        let in_tab = shown.tabs.iter().any(|tab| tab.holds(tool));
        let hidden = shown.hidden.contains(tool);
        assert!(
            in_tab != hidden,
            "{tool}: in a tab {in_tab}, hidden {hidden}"
        );
    }
    for tool in &shown.hidden {
        assert!(known.contains(tool), "{tool} hidden but no tool");
    }
    for tool in &shown.beyond {
        assert!(shown.hidden.contains(tool), "{tool} beyond but not hidden");
    }
    assert!(shown.tabs.iter().any(|tab| tab.holds(EXPORT)), "no Export");
}

/// `text`'s layout, which must read.
fn parsed(text: &str) -> Layout {
    Layout::parse(text).expect("a workspace").0
}

/// The layout `text` shows over the Complete workspace's defaults, with the build's tools.
fn layout_of(text: &str) -> (Shown, Vec<String>) {
    let defaults = default_layout();
    let (shown, warnings) = resolve(&parsed(text), &[&defaults], &known());
    holds_the_invariants(&shown, &known());
    (shown, warnings)
}

fn tab<'a>(shown: &'a Shown, id: &str) -> &'a Tab {
    let tab = shown.tabs.iter().find(|tab| tab.id == id);
    tab.unwrap_or_else(|| panic!("no tab {id}"))
}

/// The bundled Complete workspace places Collections pinned over the Photos tab's tools
/// (decision 38 and [`the_built_in_workspaces_hold_their_tabs_and_tools`]), Rotate and
/// perspective before Crop, Levels before Curves, and hides Tones.
#[test]
fn the_complete_workspace_orders_its_tools_as_the_shared_order_has_them() {
    let (workspace, _) = Workspaces::builtin().open(COMPLETE);
    assert_eq!(tab(&workspace.shown, "photos").pinned, [COLLECTIONS]);
    let adjust = tab(&workspace.shown, "adjust");
    assert_eq!(place(adjust, "levels") + 1, place(adjust, "curves"));
    assert_eq!(
        place(adjust, "dynamic_range") + 1,
        place(adjust, "tone_equalizer")
    );
    let geometry = tab(&workspace.shown, "geometry");
    assert_eq!(
        geometry.order,
        [
            "rotate_and_perspective",
            "crop",
            "orientation",
            "lens_correction"
        ]
    );
    assert_eq!(geometry.pinned, [SCOPES]);
    assert_eq!(workspace.holding("tones"), None);
    assert!(workspace.hides("tones"));
}

/// The position of `tool` in `tab`'s tools shown, which must hold it.
fn place(tab: &Tab, tool: &str) -> usize {
    let at = tab.order.iter().position(|shown| *shown == tool);
    at.unwrap_or_else(|| panic!("{tool} not in {}", tab.id))
}

/// Essentials' Adjust shows Tones right after Dynamic Range and hides the Tone Equalizer
/// (decision 131), the tools of Complete's it leaves out hidden with it.
#[test]
fn essentials_shows_tones_after_dynamic_range_and_hides_the_tone_equalizer() {
    let (workspace, _) = Workspaces::builtin().open(ESSENTIALS);
    let adjust = tab(&workspace.shown, "adjust");
    assert_eq!(place(adjust, "tones"), place(adjust, "dynamic_range") + 1);
    for tool in [
        "tone_equalizer",
        "colour_calibration",
        "primaries",
        "soften",
    ] {
        assert_eq!(workspace.holding(tool), None, "{tool}");
        assert!(workspace.hides(tool), "{tool}");
    }
}

/// A person's copy of Complete or Essentials saved before Tones was built, its `seen`
/// every other tool, gets Tones after its neighbour in that workspace's defaults: after
/// Dynamic Range in Essentials, which keeps showing the Tone Equalizer its copy lists; in
/// Complete, whose defaults place it nowhere, in no tab.
#[test]
fn a_saved_workspace_from_before_tones_gets_it_after_its_neighbour() {
    let known = known();
    let seen = (known.iter().filter(|id| **id != "tones"))
        .map(|id| format!("\"{id}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let saved = |adjust: &str| {
        format!("seen = [{seen}]\n[[tabs]]\nid = \"adjust\"\n[order]\nadjust = [{adjust}]\n")
    };
    let default = saved(
        "\"white_balance\", \"colour_calibration\", \"exposure\", \"dynamic_range\", \"tone_equalizer\"",
    );
    let (shown, _) = resolve(&parsed(&default), &[&default_layout()], &known);
    assert!(shown.hidden.contains(&"tones"));
    assert_eq!(
        tab(&shown, "adjust").order[..5],
        [
            "white_balance",
            "colour_calibration",
            "exposure",
            "dynamic_range",
            "tone_equalizer"
        ]
    );
    let essentials =
        saved("\"white_balance\", \"exposure\", \"dynamic_range\", \"tone_equalizer\"");
    let defaults = Layout::defaults(ESSENTIALS).expect("built in");
    let (shown, _) = resolve(&parsed(&essentials), &[&defaults], &known);
    holds_the_invariants(&shown, &known);
    assert_eq!(
        tab(&shown, "adjust").order[..5],
        [
            "white_balance",
            "exposure",
            "dynamic_range",
            "tones",
            "tone_equalizer"
        ]
    );
}

/// The bundled Complete workspace names only what the build has ([`names_only_what_exists`]).
/// Detail, with nothing built, is drawn disabled; the others can be chosen.
#[test]
fn the_complete_workspace_names_only_tools_and_icons_that_exist() {
    let shown = names_only_what_exists(&default_layout());
    places_every_tool(&shown, &SCOPES_PINNED);
    let enabled: Vec<bool> = shown.tabs.iter().map(Tab::enabled).collect();
    assert_eq!(enabled, [true, true, false, true, true, true, true]);
    assert_eq!(tab(&shown, "photos").order.last(), Some(&EXPORT));
    let titles: Vec<&Title> = shown.tabs.iter().map(|tab| &tab.title).collect();
    assert_eq!(titles[1], &Title::Message("tab-adjust".to_owned()));
    assert_eq!(tab(&shown, "geometry").icon, Icon::Compass);
}

/// Each built-in workspace (decisions 38 and 96) is held to its tabs, each tab's tools in
/// order and pinned, and its hidden tools, one table over both: a whole file with no name,
/// nothing in `seen` or `hidden` and no tab's title; it names only what the build has
/// ([`names_only_what_exists`]); every tool its lists leave out is in no tab, so hidden;
/// Detail, with nothing built, is drawn disabled; it opens on Adjust.
#[test]
fn the_built_in_workspaces_hold_their_tabs_and_tools() {
    /// One workspace's row: its tabs with their tools, its pinned tools, the tabs drawn
    /// enabled, and the tools it hides.
    struct Built<'a> {
        id: &'a str,
        tabs: &'a [(&'a str, &'a [&'a str])],
        pinned: &'a [(&'a str, &'a [&'a str])],
        enabled: &'a [bool],
        hidden: &'a [&'a str],
    }
    let table = [
        Built {
            id: COMPLETE,
            tabs: &DECISION_38,
            pinned: &DEFAULT_PINNED,
            enabled: &[true, true, false, true, true, true, true],
            hidden: &HIDDEN_BY_DEFAULT,
        },
        Built {
            id: ESSENTIALS,
            tabs: &ESSENTIALS_TABS,
            pinned: &ESSENTIALS_PINNED,
            enabled: &[true, true, false, true, true, true],
            hidden: &[
                "raw_black_white_point",
                "highlight_reconstruction",
                "demosaic",
                "tone_equalizer",
                "input_colour_profile",
                "colour_calibration",
                "primaries",
                "soften",
                "output_colour_profile",
                crate::info::ID,
            ],
        },
    ];
    for Built {
        id,
        tabs: recorded,
        pinned,
        enabled,
        hidden,
    } in table
    {
        let layout = Layout::defaults(id).expect("built in");
        holds_to(&layout, recorded, pinned);
        let shown = names_only_what_exists(&layout);
        for (tab_id, tools) in recorded {
            // A tool in both lists shows pinned.
            let kept = pinned_in(pinned, tab_id);
            let order: Vec<&str> = (tools.iter().copied())
                .filter(|t| known().contains(t) && !kept.contains(t))
                .collect();
            let tab = tab(&shown, tab_id);
            assert_eq!(
                (tab.pinned.as_slice(), &tab.order),
                (kept, &order),
                "{id}: {tab_id}"
            );
        }
        let flags: Vec<bool> = shown.tabs.iter().map(Tab::enabled).collect();
        assert_eq!(flags, enabled, "{id}");
        // Every tool the lists leave out is hidden, in the order the Hidden tab lists them.
        let listed: Vec<&str> = recorded.iter().flat_map(|(_, t)| t.to_vec()).collect();
        let left_out: Vec<&str> = (known().into_iter())
            .filter(|tool| *tool != SCOPES && !listed.contains(tool))
            .collect();
        let mut hides: Vec<&str> = hidden
            .iter()
            .copied()
            .filter(|t| known().contains(t))
            .collect();
        hides.sort_by_key(|tool| hidden_order(tool));
        assert_eq!(shown.hidden, hides, "{id}");
        let mut sorted = left_out.clone();
        sorted.sort_by_key(|tool| hidden_order(tool));
        assert_eq!(shown.hidden, sorted, "{id}");
        let (workspace, warnings) = Workspaces::builtin().open(id);
        assert!(warnings.is_empty(), "{id}: {warnings:?}");
        assert_eq!(workspace.shown, shown, "{id}");
        assert_eq!(workspace.opening(), workspace.position("adjust").unwrap());
    }
}

/// `tools` is a subsequence of `order`: each in it, and in the same order.
fn follows(order: &[&str], tools: &[String]) -> bool {
    let mut rest = order.iter();
    tools.iter().all(|tool| rest.any(|t| t == tool))
}

/// The built-in workspaces list their tools in one shared order ([`SHARED_ORDER`]) and differ
/// only in which tools they show: each one's tabs follow the shared tabs' order, each tab's
/// list follows that tab's shared tools' order, and a tool is in the tab the shared order
/// puts it in, so the two cannot drift apart.
#[test]
fn both_built_in_workspaces_list_their_tools_in_the_shared_order() {
    let shared_tabs: Vec<&str> = SHARED_ORDER.iter().map(|(tab, _)| *tab).collect();
    for id in [COMPLETE, ESSENTIALS] {
        let layout = Layout::defaults(id).expect("built in");
        let ids: Vec<String> = layout.tabs.iter().map(|tab| tab.id.clone()).collect();
        assert!(follows(&shared_tabs, &ids), "{id}: tabs {ids:?}");
        for tab in &layout.tabs {
            let (_, shared) = SHARED_ORDER
                .iter()
                .find(|(shared, _)| *shared == tab.id)
                .unwrap();
            let listed = layout.order.get(&tab.id).cloned().unwrap_or_default();
            assert!(follows(shared, &listed), "{id}: {}: {listed:?}", tab.id);
        }
        // The shared order puts a tool in one tab, the one each workspace lists it in.
        for (tab, tools) in &layout.order {
            for tool in tools {
                let at = SHARED_ORDER
                    .iter()
                    .find(|(_, t)| t.contains(&tool.as_str()));
                assert_eq!(
                    at.map(|(shared, _)| *shared),
                    Some(tab.as_str()),
                    "{id}: {tool}"
                );
            }
        }
    }
}

/// The Hidden tab (decision 96): id `hidden`, its title `tab-hidden`, its icon Lucide's
/// `eye-off`, nothing pinned; the workspace's hidden tools, processing tools in pipeline
/// order, first at the top, as Complete's Raw lists them, then utilities. Complete hides Tones
/// and the Info tool; Essentials every tool its six tabs leave out; Export is never in it.
#[test]
fn the_hidden_tab_lists_the_hidden_tools_in_processing_order() {
    let workspaces = Workspaces::builtin();
    let (default, _) = workspaces.open(COMPLETE);
    let tab = default.hidden_tab();
    assert_eq!(tab.id, HIDDEN);
    assert_eq!(tab.title, Title::Message("tab-hidden".to_owned()));
    assert_eq!(tab.icon, Icon::EyeOff);
    assert!(tab.pinned.is_empty());
    assert_eq!(tab.order, HIDDEN_BY_DEFAULT);
    let (essentials, _) = workspaces.open(ESSENTIALS);
    let order = &essentials.hidden_tab().order;
    let built: Vec<&str> = [
        "raw_black_white_point",
        "highlight_reconstruction",
        "demosaic",
        "tone_equalizer",
        "input_colour_profile",
        "colour_calibration",
        "primaries",
        "soften",
        "output_colour_profile",
        "info",
    ]
    .into_iter()
    .filter(|tool| known().contains(tool))
    .collect();
    assert_eq!(order, &built);
    assert!(essentials.hidden_tab().pinned.is_empty());
    for tool in order {
        assert!(essentials.hides(tool), "{tool}");
        assert_eq!(essentials.holding(tool), None, "{tool}");
    }
    // Complete's Raw lists its tools in the order the Hidden tab would.
    let raw = default.tab(default.position("raw").unwrap()).unwrap();
    let mut sorted = raw.order.clone();
    sorted.sort_by_key(|tool| hidden_order(tool));
    assert_eq!(sorted, raw.order);
    // Utilities after the processing tools, in the build's order; Export never, though the
    // file hides it.
    let text =
        "hidden = [\"export\", \"history\", \"exposure\", \"scopes\", \"raw_black_white_point\"]
                [[tabs]]\nid = \"photos\"\n";
    let (shown, _) = layout_of(text);
    assert!(!shown.hidden.contains(&EXPORT));
    let at = |tool: &str| shown.hidden.iter().position(|t| *t == tool).unwrap();
    assert!(at("raw_black_white_point") < at("exposure"));
    let utilities: Vec<&str> = (shown.hidden.iter().copied())
        .filter(|tool| !processing(tool))
        .collect();
    let first_utility = at(utilities[0]);
    assert!(shown.hidden[first_utility..].iter().all(|t| !processing(t)));
    assert!(at("scopes") < at("history"));
}

/// The workspaces are the built-in ones, Complete then Essentials, each named by its message
/// in every language, then a person's own, each `<id>.toml` that reads, by name, its file's
/// `name` or else its id: a built-in's changed copy takes its place, never listed twice; a
/// file whose name is no workspace id, or not TOML's, is not listed, a damaged one set
/// aside and one listing no tab refused, each with a warning.
#[test]
fn the_workspaces_are_the_built_in_ones_then_a_person_s_own_by_name() {
    let (none, warnings) = Workspaces::read(None);
    assert!(warnings.is_empty());
    assert_eq!(none, Workspaces::builtin());
    let folder = Folder::new("workspace-listed");
    let write = |name: &str, text: &str| std::fs::write(folder.0.join(name), text).unwrap();
    let tabs = "[[tabs]]\nid = \"photos\"\n";
    write("portraits.toml", &format!("name = \"Portraits\"\n{tabs}"));
    write("film.toml", tabs);
    write(
        "essentials.toml",
        &format!("{tabs}[order]\nphotos = [\"export\"]\n"),
    );
    write("Bad Name.toml", tabs);
    write("notes.txt", tabs);
    write("broken.toml", "[[tabs]\n");
    write("empty.toml", "name = \"Empty\"\n");
    let (workspaces, warnings) = Workspaces::read(Some(&folder.0));
    assert_eq!(warnings.len(), 2, "{warnings:?}");
    assert!(folder.0.join("broken.toml.bak").exists());
    let ids: Vec<&str> = workspaces.listed().iter().map(|l| l.id.as_str()).collect();
    assert_eq!(ids, [COMPLETE, ESSENTIALS, "film", "portraits"]);
    let names: Vec<Title> = workspaces.listed().iter().map(Listed::name).collect();
    assert_eq!(
        names,
        [
            Title::Message("workspace-complete".to_owned()),
            Title::Message("workspace-essentials".to_owned()),
            Title::Own("film".to_owned()),
            Title::Own("Portraits".to_owned()),
        ]
    );
    for locale in Locale::ALL {
        let words = Translator::new(locale);
        for id in builtin_ids() {
            assert!(words.has(&format!("workspace-{id}")), "{locale:?}: {id}");
        }
    }
    let essentials = &workspaces.listed()[1];
    assert!(essentials.builtin);
    assert_ne!(
        Some(&essentials.layout),
        Layout::defaults(ESSENTIALS).as_ref()
    );
    // Each opens as listed; an id of none, Complete, with a warning.
    let (portraits, warnings) = workspaces.open("portraits");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(portraits.id, "portraits");
    let (shown, warnings) = workspaces.open("empty");
    assert_eq!(shown.id, COMPLETE);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
}

/// A person's own workspace's new tools go by the Complete workspace's tabs alone: a tab
/// Complete lacks, as darktable's `base`, takes none, its own title its id.
#[test]
fn a_person_s_own_new_tools_go_by_default_s_tabs_alone() {
    let folder = Folder::new("workspace-own-base");
    let text = "[[tabs]]\nid = \"photos\"\n[[tabs]]\nid = \"base\"\n\
                [order]\nphotos = [\"collections\", \"export\"]\nbase = [\"exposure\"]\n";
    std::fs::write(folder.0.join("mine.toml"), text).unwrap();
    let (workspace, warnings) = Workspace::open(Some(&folder.0), "mine");
    assert!(warnings.is_empty(), "{warnings:?}");
    holds_the_invariants(&workspace.shown, &known());
    let base = tab(&workspace.shown, "base");
    assert!(base.pinned.is_empty());
    assert_eq!(base.order, ["exposure"]);
    assert_eq!(base.title, Title::Own("base".to_owned()));
    for tool in ["white_balance", "dynamic_range", "demosaic", "scopes"] {
        assert!(workspace.shown.hidden.contains(&tool), "{tool}");
    }
}

/// With no file, the Complete workspace is its defaults, but the Toolbar's list, which only
/// a Toolbar change writes, its Toolbar the defaults' all the same, and opens on Adjust,
/// which holds the tools every edit starts with.
#[test]
fn the_complete_workspace_with_no_file_is_its_defaults() {
    let folder = Folder::new("workspace-none");
    let (workspace, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(workspace, Workspace::builtin_complete());
    let defaults = default_layout();
    assert_eq!(workspace.layout.toolbar, None);
    assert_eq!(Some(workspace.toolbar()), defaults.toolbar.as_deref());
    let without = Layout {
        toolbar: None,
        ..defaults
    };
    assert_eq!(workspace.layout, without);
    assert_eq!(workspace.opening(), workspace.position("adjust").unwrap());
    assert!(!workspace.newer);
    let (none, warnings) = Workspace::open(None, COMPLETE);
    assert!(warnings.is_empty());
    assert_eq!(none, workspace);
}

/// Step 1: an id in both lists stays pinned, one twice in a list keeps its first place, and
/// an id this build does not know, as an import tool's, is skipped.
#[test]
fn each_tab_takes_its_lists_once_each() {
    let (shown, _) = layout_of(
        "[[tabs]]\nid = \"photos\"\n[[tabs]]\nid = \"skin\"\n\
         [pinned]\nskin = [\"scopes\", \"exposure\"]\n\
         [order]\nphotos = [\"collections\", \"export\"]\n\
         skin = [\"exposure\", \"white_balance\", \"vignetting\", \"white_balance\", \"ingest\"]\n\
         seen = []\n",
    );
    let skin = tab(&shown, "skin");
    assert_eq!(skin.pinned, ["scopes", "exposure"]);
    assert_eq!(skin.order, ["white_balance", "vignetting"]);
    assert_eq!(skin.title, Title::Own("skin".to_owned()));
    assert_eq!(skin.icon, OWN_TAB_ICON);
}

/// Step 2: a tool `hidden` names is in no tab, whatever the lists say, but Export, which
/// is never hidden.
#[test]
fn hidden_wins_over_the_lists_but_for_export() {
    let (shown, _) = layout_of(
        "hidden = [\"vignetting\", \"export\"]\n\
         [[tabs]]\nid = \"photos\"\n[[tabs]]\nid = \"effects\"\n\
         [order]\nphotos = [\"collections\", \"export\"]\neffects = [\"vignetting\", \"grain\"]\n",
    );
    assert_eq!(tab(&shown, "effects").order, ["grain", "soften"]);
    assert!(shown.hidden.contains(&"vignetting"));
    assert_eq!(
        tab(&shown, "photos").order,
        ["collections", "metadata", "styles", "export"]
    );
    assert!(!shown.hidden.contains(&EXPORT));
}

/// Step 3: a new tool, one the file names nowhere, goes into each tab shown whose id is one
/// of its default tabs, after its nearest preceding neighbour there that the tab holds,
/// pinned where its default is pinned, Scopes into each; with none of its default tabs, it
/// is hidden.
#[test]
fn a_new_tool_joins_its_default_tabs_after_its_neighbour() {
    let known = known();
    let seen: Vec<&str> = known
        .iter()
        .copied()
        .filter(|id| !["exposure", "scopes", "grain"].contains(id))
        .collect();
    let seen = seen
        .iter()
        .map(|id| format!("\"{id}\""))
        .collect::<Vec<_>>()
        .join(", ");
    let (shown, _) = layout_of(&format!(
        "seen = [{seen}]\n\
         [[tabs]]\nid = \"adjust\"\n[[tabs]]\nid = \"raw\"\n[[tabs]]\nid = \"skin\"\n\
         [order]\nadjust = [\"dynamic_range\", \"colour_calibration\"]\nraw = [\"demosaic\"]\n\
         skin = [\"collections\", \"export\"]\n"
    ));
    // After its nearest preceding neighbour in Adjust's defaults that the tab holds,
    // Colour Calibration, though the tab lists that after AgX.
    assert_eq!(
        tab(&shown, "adjust").order,
        ["dynamic_range", "colour_calibration", "exposure"]
    );
    assert_eq!(tab(&shown, "adjust").pinned, ["scopes"]);
    assert_eq!(tab(&shown, "raw").pinned, ["scopes"]);
    // A tab of a person's own is no tool's default tab.
    assert!(tab(&shown, "skin").pinned.is_empty());
    // Grain's only default tab, Effects, is not in the workspace.
    assert!(shown.hidden.contains(&"grain"));
}

/// A new tool with no default neighbour the tab holds goes to its top; one the defaults
/// list first, too.
#[test]
fn a_new_tool_with_no_neighbour_goes_to_the_top() {
    let (shown, _) = layout_of(
        "seen = [\"vignetting\", \"soften\"]\n\
         [[tabs]]\nid = \"effects\"\n[order]\neffects = [\"soften\", \"vignetting\"]\n",
    );
    // Grain follows Vignetting in Effects' defaults.
    assert_eq!(
        tab(&shown, "effects").order,
        ["soften", "vignetting", "grain", EXPORT]
    );
    let (shown, _) = shown_with_seen_but(&["white_balance"], "adjust", &["exposure"]);
    assert_eq!(tab(&shown, "adjust").order[0], "white_balance");
}

/// The layout of a workspace of one tab, `tab`, listing `order`, whose `seen` names every
/// tool but `new`.
fn shown_with_seen_but(new: &[&str], tab: &str, order: &[&str]) -> (Shown, Vec<String>) {
    let quoted = |ids: &mut dyn Iterator<Item = &str>| {
        ids.map(|id| format!("\"{id}\""))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let known = known();
    let seen = quoted(&mut known.iter().copied().filter(|id| !new.contains(id)));
    let order = quoted(&mut order.iter().copied());
    layout_of(&format!(
        "seen = [{seen}]\n[[tabs]]\nid = \"{tab}\"\n[order]\n{tab} = [{order}]\n"
    ))
}

/// Step 4: a tool `seen` names that is in no tab is hidden, as a hand edit that drops a
/// tool from every list hides it.
#[test]
fn a_seen_tool_in_no_tab_is_hidden() {
    let (shown, _) = shown_with_seen_but(&[], "adjust", &["exposure"]);
    assert_eq!(tab(&shown, "adjust").order, ["exposure", EXPORT]);
    assert!(shown.hidden.contains(&"white_balance"));
    assert!(shown.hidden.contains(&"collections"));
    assert!(shown.beyond.is_empty());
}

/// Step 5: Export in no tab shown goes to the end of the Photos tab where it is shown,
/// else of the first tab that can be chosen, else of the first tab.
#[test]
fn export_goes_to_the_photos_tab_else_the_first_holding_tools() {
    let (shown, _) = layout_of(
        "[[tabs]]\nid = \"skin\"\n[[tabs]]\nid = \"photos\"\n\
         [order]\nskin = [\"exposure\"]\nphotos = [\"collections\"]\n",
    );
    assert_eq!(
        tab(&shown, "photos").order,
        ["collections", "metadata", "styles", EXPORT]
    );
    let (shown, _) = shown_with_seen_but(&[], "skin", &[]);
    assert_eq!(tab(&shown, "skin").order, [EXPORT]);
    let (shown, _) = layout_of(
        "seen = [\"exposure\", \"scopes\"]\n\
         [[tabs]]\nid = \"look\"\n[[tabs]]\nid = \"skin\"\n\
         [pinned]\nlook = [\"scopes\"]\n[order]\nskin = [\"exposure\"]\n",
    );
    // Scopes alone leaves a tab with nothing to work with.
    assert_eq!(tab(&shown, "skin").order, ["exposure", EXPORT]);
}

/// At most twelve tabs show; one past them is not, with a warning, its only tools hidden
/// but never written into `hidden` (`beyond`), and no new tool placed there.
#[test]
fn a_tab_past_the_twelfth_is_not_shown() {
    let mut text = String::new();
    for i in 1..=12 {
        text.push_str(&format!("[[tabs]]\nid = \"tab-{i}\"\n"));
    }
    text.push_str("[[tabs]]\nid = \"effects\"\n[order]\neffects = [\"vignetting\"]\n");
    text.push_str("tab-1 = [\"collections\", \"export\"]\n");
    let (shown, warnings) = layout_of(&text);
    assert_eq!(shown.tabs.len(), MOST_TABS);
    assert!(!shown.tabs.iter().any(|tab| tab.id == "effects"));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("effects"));
    assert_eq!(shown.beyond, ["vignetting"]);
    // Grain and Soften, new, have no default tab shown.
    assert!(shown.hidden.contains(&"grain"));
    assert!(!shown.beyond.contains(&"grain"));
}

/// A tab listed twice shows once, the first; the Hidden tab's id is no file's tab; a
/// built-in tab's title is its message, and its icon the built-in's where the file names
/// none; a written title and icon win; an icon this build lacks is the own tabs' icon,
/// with a warning.
#[test]
fn tabs_take_their_titles_and_icons() {
    let (shown, warnings) = layout_of(
        "[[tabs]]\nid = \"adjust\"\n[[tabs]]\nid = \"adjust\"\n[[tabs]]\nid = \"hidden\"\n\
         [[tabs]]\nid = \"raw\"\ntitle = \"Sensor\"\nicon = \"detail\"\n\
         [[tabs]]\nid = \"skin\"\ntitle = \"Skin\"\nicon = \"no-such-icon\"\n\
         [order]\nadjust = [\"exposure\"]\n",
    );
    let ids: Vec<&str> = shown.tabs.iter().map(|tab| tab.id.as_str()).collect();
    assert_eq!(ids, ["adjust", "raw", "skin"]);
    assert_eq!(warnings.len(), 3, "{warnings:?}");
    let adjust = tab(&shown, "adjust");
    assert_eq!(
        (&adjust.title, adjust.icon),
        (&Title::Message("tab-adjust".into()), Icon::Sliders)
    );
    let raw = tab(&shown, "raw");
    assert_eq!(
        (&raw.title, raw.icon),
        (&Title::Own("Sensor".into()), Icon::Detail)
    );
    let skin = tab(&shown, "skin");
    assert_eq!(
        (&skin.title, skin.icon),
        (&Title::Own("Skin".into()), OWN_TAB_ICON)
    );
}

/// A file that is no TOML, or no UTF-8, is set aside as `<id>.toml.bak`, with a warning, and
/// the built-in's defaults apply.
#[test]
fn a_damaged_file_is_set_aside_and_the_defaults_apply() {
    for (name, bytes) in [
        ("toml", &b"[[tabs]\nid = "[..]),
        ("utf8", &b"name = \"\xff\"\n"[..]),
    ] {
        let folder = Folder::new(&format!("workspace-damaged-{name}"));
        let file = folder.0.join("complete.toml");
        std::fs::write(&file, bytes).unwrap();
        let (workspace, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
        assert_eq!(workspace, Workspace::builtin_complete());
        assert_eq!(warnings.len(), 1, "{warnings:?}");
        assert!(warnings[0].contains("set aside"), "{warnings:?}");
        assert!(!file.exists());
        assert_eq!(
            std::fs::read(folder.0.join("complete.toml.bak")).unwrap(),
            bytes
        );
    }
}

/// A damaged file never replaces an earlier one set aside: the next free numbered name
/// takes it.
#[test]
fn an_earlier_backup_is_kept() {
    let folder = Folder::new("workspace-backups");
    let file = folder.0.join("complete.toml");
    for (i, text) in ["first [", "second [", "third ["].into_iter().enumerate() {
        std::fs::write(&file, text).unwrap();
        let (_, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
        let name = [
            "complete.toml.bak",
            "complete.toml.1.bak",
            "complete.toml.2.bak",
        ][i];
        assert!(warnings[0].contains(name), "{warnings:?}");
    }
    let kept = |name: &str| std::fs::read_to_string(folder.0.join(name)).unwrap();
    assert_eq!(kept("complete.toml.bak"), "first [");
    assert_eq!(kept("complete.toml.1.bak"), "second [");
    assert_eq!(kept("complete.toml.2.bak"), "third [");
    assert!(!file.exists());
}

/// A file listing no tab is refused, with a warning, and left as it is: the built-in's
/// defaults apply, and a person's own does not open, the Complete workspace shown.
#[test]
fn a_file_listing_no_tab_is_refused() {
    let folder = Folder::new("workspace-no-tab");
    for id in [COMPLETE, "portraits"] {
        let text = "version = 1\nhidden = [\"grain\"]\n[[tabs]]\nid = \"hidden\"\n";
        std::fs::write(folder.0.join(format!("{id}.toml")), text).unwrap();
        let (workspace, warnings) = Workspace::open(Some(&folder.0), id);
        assert_eq!(workspace, Workspace::builtin_complete(), "{id}");
        assert!(
            warnings.iter().any(|w| w.contains("lists no tab")),
            "{warnings:?}"
        );
        let kept = std::fs::read_to_string(folder.0.join(format!("{id}.toml"))).unwrap();
        assert_eq!(kept, text);
    }
}

/// A newer version's file is read for what this build knows, and marked never to be
/// written, with a warning.
#[test]
fn a_newer_version_s_file_is_read_and_never_written() {
    let folder = Folder::new("workspace-newer");
    let text = "version = 2\nmood = \"calm\"\n[[tabs]]\nid = \"photos\"\nshape = \"round\"\n\
                [order]\nphotos = [\"collections\", \"export\", \"keywords\"]\n";
    std::fs::write(folder.0.join("complete.toml"), text).unwrap();
    let (workspace, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(workspace.newer);
    assert!(warnings.iter().any(|w| w.contains("newer")), "{warnings:?}");
    assert_eq!(
        tab(&workspace.shown, "photos").order,
        ["collections", "metadata", "styles", EXPORT]
    );
    holds_the_invariants(&workspace.shown, &known());
}

/// A person's own workspace is used by naming it in settings and writing its file; its
/// new tools go by the Complete workspace's tabs. One settings name without a file, or by an
/// id no file can have, opens the Complete workspace, with a warning, a changed copy of it
/// where the folder holds one.
#[test]
fn a_person_s_own_workspace_opens_from_its_file() {
    let folder = Folder::new("workspace-own");
    let text = "name = \"Portraits\"\n\
                [[tabs]]\nid = \"photos\"\n[[tabs]]\nid = \"skin\"\ntitle = \"Skin\"\nicon = \"adjust\"\n\
                [[tabs]]\nid = \"adjust\"\n\
                [order]\nphotos = [\"collections\"]\nskin = [\"exposure\"]\nadjust = [\"dynamic_range\"]\n";
    std::fs::write(folder.0.join("portraits.toml"), text).unwrap();
    let (workspace, warnings) = Workspace::open(Some(&folder.0), "portraits");
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(workspace.id, "portraits");
    assert_eq!(workspace.layout.name.as_deref(), Some("Portraits"));
    let shown = &workspace.shown;
    holds_the_invariants(shown, &known());
    assert_eq!(
        tab(shown, "photos").order,
        ["collections", "metadata", "styles", EXPORT]
    );
    assert_eq!(tab(shown, "skin").order, ["exposure"]);
    // Every other tool of Adjust's defaults joins it, in their order around Dynamic Range,
    // Exposure being in Skin, Tones in no tab of Complete's.
    let adjust = tab(shown, "adjust");
    assert_eq!(adjust.pinned, ["scopes"]);
    assert_eq!(
        adjust.order[..5],
        [
            "white_balance",
            "colour_calibration",
            "dynamic_range",
            "tone_equalizer",
            "haze_removal"
        ]
    );
    // Raw's, Effects' and Geometry's tools have no tab here; History's neither.
    for tool in ["demosaic", "vignetting", "orientation", "history"] {
        assert!(shown.hidden.contains(&tool), "{tool}");
    }
    assert_eq!(workspace.opening(), workspace.position("skin").unwrap());
    // Changed: the Complete workspace's copy in the folder.
    let changed = "[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    std::fs::write(folder.0.join("complete.toml"), changed).unwrap();
    for id in ["landscapes", "Bad id", ""] {
        let (workspace, warnings) = Workspace::open(Some(&folder.0), id);
        assert_eq!(workspace.id, COMPLETE, "{id}");
        assert_eq!(warnings.len(), 1, "{id}: {warnings:?}");
        assert_eq!(workspace.layout, parsed(changed));
    }
}

/// A workspace id is lower-case letters, digits and hyphens.
#[test]
fn a_workspace_id_is_its_file_s_name() {
    for id in ["complete", "portraits", "film-2", "a"] {
        assert!(valid_id(id), "{id}");
    }
    for id in ["", "Portraits", "film_2", "../x", "a.b", "é"] {
        assert!(!valid_id(id), "{id}");
    }
}

/// What cannot be read of a file is skipped with a warning, and the rest read: a tab
/// with no id, a title that is no text, lists that are no lists.
#[test]
fn what_cannot_be_read_is_skipped() {
    let (layout, warnings) = Layout::parse(
        "version = \"one\"\nname = 3\nhidden = \"grain\"\nseen = [\"exposure\", 4]\n\
         [[tabs]]\ntitle = \"No id\"\n[[tabs]]\nid = \"skin\"\ntitle = 5\n\
         [pinned]\nskin = \"scopes\"\n[order]\nskin = [\"exposure\"]\n",
    )
    .expect("a workspace");
    assert_eq!(warnings.len(), 7, "{warnings:?}");
    assert_eq!(layout.version, VERSION);
    assert_eq!(layout.name, None);
    assert_eq!(layout.tabs.len(), 1);
    assert_eq!(layout.tabs[0].title, None);
    assert!(layout.hidden.is_empty());
    assert_eq!(layout.seen, ["exposure"]);
    assert_eq!(layout.pinned["skin"], Vec::<String>::new());
    assert_eq!(layout.order["skin"], ["exposure"]);
    assert_eq!(Layout::parse("name = \"x\"\n"), Err(Refused::NoTab));
    assert!(matches!(Layout::parse("[["), Err(Refused::Damaged(_))));
}

/// The Toolbar's default list (decision 92), in both built-in workspaces.
const TOOLBAR: [&str; 19] = [
    "browser",
    "browser-grid",
    "import",
    "export",
    "reset",
    "undo",
    "redo",
    "auto-adjust",
    "flexible-space",
    "cursors",
    "jobs",
    "save-state",
    "flexible-space",
    "guides",
    "space",
    "copy-edit",
    "apply-edit",
    "learn",
    "tools-panel",
];

/// Both built-in workspaces hold the default list as their Toolbar, every id one this build
/// can place, each drawn.
#[test]
fn the_built_in_workspaces_hold_the_default_toolbar() {
    for id in builtin_ids() {
        let (workspace, _) = Workspaces::builtin().open(id);
        assert_eq!(workspace.toolbar(), TOOLBAR, "{id}");
        let drawn = crate::toolbar::listed(TOOLBAR);
        let ids: Vec<&str> = drawn.iter().map(|placed| placed.id).collect();
        assert_eq!(ids, TOOLBAR, "{id}");
    }
}

/// The design system's default list, which its gallery and tests draw
/// (`apertrust_ui::gallery::toolbar_entries`), is the one the app ships.
#[test]
fn the_gallery_s_toolbar_is_the_default_list() {
    use apertrust_ui::components::ToolbarEntry;
    let entries = apertrust_ui::gallery::toolbar_entries(&eframe::egui::Context::default(), &[]);
    let ids: Vec<&str> = (entries.iter())
        .map(|entry| match entry {
            ToolbarEntry::Button(button) => button.id(),
            ToolbarEntry::Space => "space",
            ToolbarEntry::FlexibleSpace => "flexible-space",
            ToolbarEntry::Cursors => "cursors",
            ToolbarEntry::Jobs => "jobs",
            ToolbarEntry::SaveState => "save-state",
        })
        .collect();
    assert_eq!(ids, TOOLBAR);
}

/// A file with no `toolbar` takes its defaults': a built-in's changed copy its bundled
/// list, a person's own Complete's. One that is no list does too, with a warning; an empty
/// list is a Toolbar with nothing on it.
#[test]
fn a_file_with_no_toolbar_list_takes_its_defaults() {
    let folder = Folder::new("workspace-no-toolbar");
    let tabs = "[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    std::fs::write(folder.0.join("essentials.toml"), tabs).unwrap();
    std::fs::write(folder.0.join("portraits.toml"), tabs).unwrap();
    let no_list = format!("toolbar = \"undo\"\n{tabs}");
    std::fs::write(folder.0.join("film.toml"), no_list).unwrap();
    std::fs::write(folder.0.join("bare.toml"), format!("toolbar = []\n{tabs}")).unwrap();
    let (workspaces, warnings) = Workspaces::read(Some(&folder.0));
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].contains("film.toml: toolbar is no list"),
        "{warnings:?}"
    );
    for id in [ESSENTIALS, "portraits", "film"] {
        let (workspace, _) = workspaces.open(id);
        assert_eq!(workspace.layout.toolbar, None, "{id}");
        assert_eq!(workspace.toolbar(), TOOLBAR, "{id}");
    }
    assert!(workspaces.open("bare").0.toolbar().is_empty());
}

/// The file's list is read as it is, ids this build does not know kept in their places and
/// skipped as it is drawn, a part listed twice drawn once (decision 92).
#[test]
fn an_unknown_toolbar_id_is_kept_and_skipped_as_drawn() {
    let (shown, warnings) = layout_of(
        "toolbar = [\"import\", \"cull\", \"space\", \"undo\", \"space\", \"import\"]\n\
         [[tabs]]\nid = \"photos\"\n",
    );
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(
        shown.toolbar,
        ["import", "cull", "space", "undo", "space", "import"]
    );
    let drawn = crate::toolbar::listed(shown.toolbar.iter().map(String::as_str));
    let ids: Vec<&str> = drawn.iter().map(|placed| placed.id).collect();
    assert_eq!(ids, ["import", "space", "undo", "space"]);
}

/// Switching workspace switches the Toolbar: each keeps its own list.
#[test]
fn each_workspace_has_its_own_toolbar() {
    let folder = Folder::new("workspace-toolbars");
    let own = "toolbar = [\"undo\", \"redo\"]\n[[tabs]]\nid = \"photos\"\n";
    std::fs::write(folder.0.join("portraits.toml"), own).unwrap();
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    assert_eq!(workspaces.open("portraits").0.toolbar(), ["undo", "redo"]);
    assert_eq!(workspaces.open(COMPLETE).0.toolbar(), TOOLBAR);
}

/// The Complete workspace as built, with no file.
fn complete_workspace() -> Workspace {
    Workspaces::builtin().open(COMPLETE).0
}

/// The tab `id` of `workspace`'s layout shown.
fn shown_tab<'a>(workspace: &'a Workspace, id: &str) -> &'a Tab {
    tab(&workspace.shown, id)
}

/// `change` applied to `workspace`, which must move something; the layout shown holds the
/// invariants after it.
fn moved(workspace: &mut Workspace, change: Move) {
    assert!(workspace.apply(&change), "{change:?} moved nothing");
    holds_the_invariants(&workspace.shown, &known());
}

/// Settled, a layout shows what it showed: written whole, a built-in workspace reads back
/// as the same layout, every tool in `seen` and none hidden by it.
#[test]
fn a_settled_layout_shows_what_it_showed() {
    for id in [COMPLETE, ESSENTIALS] {
        let workspace = Workspaces::builtin().open(id).0;
        let known = known();
        let settled = workspace.layout.settled(&workspace.shown, &known);
        let defaults = Layout::defaults(id).unwrap();
        let (shown, warnings) = resolve(&settled, &[&defaults], &known);
        assert!(warnings.is_empty(), "{id}: {warnings:?}");
        assert_eq!(shown, workspace.shown, "{id}");
        for tool in &known {
            assert!(settled.seen.iter().any(|seen| seen == tool), "{id}: {tool}");
        }
        let hidden: Vec<&str> = settled.hidden.iter().map(String::as_str).collect();
        assert_eq!(hidden, workspace.shown.hidden, "{id}");
    }
}

/// Settling keeps what this build does not know at its place: an id after the tool it
/// followed, one first where it followed none, a tab's lists the file has no tab for, and
/// a hidden id.
#[test]
fn settling_keeps_unknown_ids_in_their_places() {
    let layout = parsed(
        "hidden = [\"future-hidden\"]\n\
         [[tabs]]\nid = \"photos\"\n[[tabs]]\nid = \"adjust\"\n\
         [order]\nphotos = [\"collections\", \"export\"]\n\
         adjust = [\"future-first\", \"exposure\", \"future-after\", \"white_balance\"]\n\
         elsewhere = [\"grain\"]\n",
    );
    let defaults = default_layout();
    let known = known();
    let (shown, _) = resolve(&layout, &[&defaults], &known);
    let settled = layout.settled(&shown, &known);
    // Adjust's tools the file names nowhere join it as new, after their neighbours.
    let adjust = &settled.order["adjust"];
    assert_eq!(adjust[..3], ["future-first", "exposure", "future-after"]);
    assert!(adjust[3..].iter().any(|t| t == "white_balance"));
    assert_eq!(settled.order["elsewhere"], ["grain"]);
    assert_eq!(
        settled.hidden.first().map(String::as_str),
        Some("future-hidden")
    );
}

/// Pin Tool puts a tool at the end of its tab's pinned list; Unpin Tool at the top of the
/// scrolling list. Neither touches another tab, and pinning a pinned tool moves nothing.
#[test]
fn pin_and_unpin() {
    let mut workspace = complete_workspace();
    let pin = |tool| Move::Pin {
        tool,
        tab: "adjust".to_owned(),
    };
    let unpin = |tool| Move::Unpin {
        tool,
        tab: "adjust".to_owned(),
    };
    moved(&mut workspace, pin("exposure"));
    let tab = shown_tab(&workspace, "adjust");
    assert_eq!(tab.pinned, ["scopes", "exposure"]);
    assert!(!tab.order.contains(&"exposure"));
    assert!(!workspace.apply(&pin("exposure")));
    moved(&mut workspace, unpin("exposure"));
    let tab = shown_tab(&workspace, "adjust");
    assert_eq!(tab.pinned, ["scopes"]);
    assert_eq!(tab.order.first(), Some(&"exposure"));
    assert!(!workspace.apply(&unpin("exposure")));
    // Scopes unpinned in Adjust stays pinned in Detail.
    moved(&mut workspace, unpin(SCOPES));
    assert_eq!(shown_tab(&workspace, "detail").pinned, [SCOPES]);
    assert_eq!(shown_tab(&workspace, "adjust").order.first(), Some(&SCOPES));
}

/// Move Tool Up and Move Tool Down move a tool one place in its own list, pinned or not,
/// and nothing at either end; the place screen readers hear counts the pinned first.
#[test]
fn up_and_down_stop_at_the_ends() {
    let mut workspace = complete_workspace();
    let up = |tool| Move::Up {
        tool,
        tab: "effects".to_owned(),
    };
    let down = |tool| Move::Down {
        tool,
        tab: "effects".to_owned(),
    };
    let order = |w: &Workspace| shown_tab(w, "effects").order.clone();
    let before = order(&workspace);
    let (first, last) = (before[0], before[before.len() - 1]);
    assert!(!workspace.apply(&up(first)));
    assert!(!workspace.apply(&down(last)));
    moved(&mut workspace, down(first));
    assert_eq!(order(&workspace)[..2], [before[1], before[0]]);
    moved(&mut workspace, up(first));
    assert_eq!(order(&workspace), before);
    // The place: Scopes pinned first, so the first of the scrolling list is second.
    let at = workspace.position("effects").unwrap();
    let place = workspace.place(first, at).unwrap();
    assert_eq!((place.at, place.of), (2, before.len() + 1));
    assert!(!place.up && place.down && !place.pinned);
    // Alone in the pinned list, Scopes moves neither way.
    let scopes = workspace.place(SCOPES, at).unwrap();
    assert!(scopes.pinned && !scopes.up && !scopes.down);
    assert!(!workspace.apply(&down(SCOPES)));
}

/// A move of `tool` from the tab `from` to the tab `to`.
fn to_tab(tool: &'static str, from: &str, to: &str) -> Move {
    Move::ToTab {
        tool,
        from: Some(from.to_owned()),
        to: to.to_owned(),
    }
}

/// Move Tool to Tab takes a tool out of its tab into another, unpinned, as a drop on the
/// tab's icon: a processing tool at its place in the pipeline among the tab's processing
/// tools, a utility at the top. A tool in several tabs leaves only the one it moves from;
/// a tab holding it already takes nothing.
#[test]
fn move_to_tab_places_a_tool_as_a_drop_on_its_icon() {
    let mut workspace = complete_workspace();
    // Vignetting, after the processing tool of Adjust nearest before it in the pipeline,
    // whatever order Adjust lists them in.
    moved(&mut workspace, to_tab("vignetting", "effects", "adjust"));
    assert!(!shown_tab(&workspace, "effects").holds("vignetting"));
    let adjust = &shown_tab(&workspace, "adjust").order;
    let at = adjust.iter().position(|t| *t == "vignetting").unwrap();
    let (_, place) = hidden_order("vignetting");
    let nearest = (adjust.iter())
        .filter(|tool| **tool != "vignetting" && !hidden_order(tool).0)
        .filter(|tool| hidden_order(tool).1 < place)
        .max_by_key(|tool| hidden_order(tool).1)
        .expect("a processing tool before it");
    assert_eq!(adjust[at - 1], *nearest);
    // Raw's Demosaic, early, lands before the first that runs after it.
    moved(&mut workspace, to_tab("demosaic", "raw", "effects"));
    let effects = &shown_tab(&workspace, "effects").order;
    assert_eq!(effects.first(), Some(&"demosaic"));
    // A utility goes to the top.
    moved(&mut workspace, to_tab("collections", "photos", "adjust"));
    let adjust = &shown_tab(&workspace, "adjust").order;
    assert_eq!(adjust.first(), Some(&"collections"));
    // Scopes leaves Adjust alone; Effects keeps it; a tab holding it takes nothing.
    moved(&mut workspace, to_tab(SCOPES, "adjust", "photos"));
    assert!(!shown_tab(&workspace, "adjust").holds(SCOPES));
    assert!(shown_tab(&workspace, "effects").holds(SCOPES));
    assert!(!workspace.apply(&to_tab(SCOPES, "effects", "photos")));
}

/// A move to a tab takes the tool out of `hidden` too, where a hand edit hid it after the
/// move was made and before it was written, so the tool shows in the tab it was moved to.
#[test]
fn a_move_to_a_tab_unhides_a_tool_a_hand_edit_hid() {
    // As the file's writer replays a move on the file it read again: the layout as read,
    // the move applied to it directly.
    let mut layout = complete_workspace().layout;
    layout.hidden.push("exposure".to_owned());
    assert!(layout.apply(&to_tab("exposure", "adjust", "raw"), &known()));
    assert!(!layout.hidden.iter().any(|t| t == "exposure"));
    assert!(
        layout
            .order
            .get("raw")
            .is_some_and(|raw| raw.iter().any(|t| t == "exposure"))
    );
}

/// Remove Tool takes a tool out of every tab into `hidden`, never Export; Show Tool in Tab
/// brings a hidden one back to a tab, out of `hidden`, and `section-show` to its first
/// default tab shown, else the first tab shown that can be chosen.
#[test]
fn remove_and_show() {
    let mut workspace = complete_workspace();
    moved(&mut workspace, Move::Hide { tool: "vignetting" });
    assert!(workspace.hides("vignetting"));
    assert!(workspace.layout.hidden.iter().any(|t| t == "vignetting"));
    assert!(workspace.hidden_tab().holds("vignetting"));
    assert!(!workspace.apply(&Move::Hide { tool: "vignetting" }));
    // Scopes leaves every tab.
    moved(&mut workspace, Move::Hide { tool: SCOPES });
    assert!(workspace.tabs().iter().all(|tab| !tab.holds(SCOPES)));
    assert!(!workspace.apply(&Move::Hide { tool: EXPORT }));
    assert!(workspace.holding(EXPORT).is_some());
    // Back to its default tab.
    assert_eq!(
        workspace.show_in("vignetting"),
        workspace.position("effects")
    );
    let show = Move::ToTab {
        tool: "vignetting",
        from: None,
        to: "effects".to_owned(),
    };
    moved(&mut workspace, show);
    assert!(!workspace.hides("vignetting"));
    assert!(!workspace.layout.hidden.iter().any(|t| t == "vignetting"));
    // Essentials has no Raw: the first tab that can be chosen.
    let essentials = Workspaces::builtin().open(ESSENTIALS).0;
    assert!(essentials.hides("demosaic"));
    assert_eq!(
        essentials.show_in("demosaic"),
        essentials.position("photos")
    );
}

/// A move made in a workspace is kept for it, so switching back shows it.
#[test]
fn a_move_is_kept_for_the_switch_back() {
    let mut workspaces = Workspaces::builtin();
    let (mut workspace, _) = workspaces.open(COMPLETE);
    moved(&mut workspace, Move::Hide { tool: "grain" });
    workspaces.keep(&workspace);
    let (again, _) = workspaces.open(COMPLETE);
    assert!(again.hides("grain"));
    assert_eq!(again.shown, workspace.shown);
}

/// The workspace `id`'s file in `folder`, as written.
fn written(folder: &Folder, id: &str) -> Layout {
    let file = folder.0.join(format!("{id}.toml"));
    parsed(&std::fs::read_to_string(file).expect("written"))
}

/// The ids of `layout`'s tabs, in order.
fn tab_ids(layout: &Layout) -> Vec<&str> {
    layout.tabs.iter().map(|tab| tab.id.as_str()).collect()
}

/// `change`, made in `workspace`, handed to `files` at `now`.
fn move_in(files: &mut Files, workspace: &mut Workspace, change: Move, now: Instant) {
    moved(workspace, change.clone());
    files.moved(workspace, change, now);
}

/// The moves are written once the layout has stood still for a second, not before; a
/// built-in workspace's first write is its file whole, read back as the layout shown.
#[test]
fn moves_are_written_once_the_layout_has_stood_still() {
    let folder = Folder::new("workspace-still");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    let start = Instant::now();
    let pin = Move::Pin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    move_in(&mut files, &mut workspace, pin, start);
    let soon = files.poll(start + Duration::from_millis(400));
    assert_eq!(soon, Some(Duration::from_millis(600)));
    files.wait();
    assert!(!folder.0.join("complete.toml").exists(), "written too soon");
    // Another move starts the second again.
    let later = start + Duration::from_millis(900);
    let hide = Move::Hide { tool: "grain" };
    move_in(&mut files, &mut workspace, hide, later);
    assert!(files.poll(start + files::DELAY).is_some());
    files.wait();
    assert!(!folder.0.join("complete.toml").exists(), "written too soon");
    assert_eq!(files.poll(later + files::DELAY), None);
    files.wait();
    let layout = written(&folder, COMPLETE);
    assert_eq!(layout.pinned["adjust"], ["scopes", "exposure"]);
    assert!(layout.hidden.iter().any(|t| t == "grain"));
    assert!(known().iter().all(|t| layout.seen.iter().any(|s| s == t)));
    assert_eq!(tab_ids(&layout), tab_ids(&default_layout()));
    let (read, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(read.shown, workspace.shown);
    // Nothing more moved, nothing more to write.
    assert_eq!(files.poll(later + Duration::from_secs(5)), None);
}

/// A switch writes at once, and so does exit; with nothing moved, nothing is written.
#[test]
fn a_switch_and_exit_write_at_once() {
    let folder = Folder::new("workspace-at-once");
    let mut files = Files::new(folder.0.clone());
    files.write_now();
    files.wait();
    assert!(
        folder.files().is_empty(),
        "nothing moved: {:?}",
        folder.files()
    );
    let now = Instant::now();
    let mut workspace = complete_workspace();
    move_in(
        &mut files,
        &mut workspace,
        Move::Hide { tool: "grain" },
        now,
    );
    files.write_now();
    files.wait();
    assert!(
        written(&folder, COMPLETE)
            .hidden
            .iter()
            .any(|t| t == "grain")
    );
    let mut essentials = Workspaces::builtin().open(ESSENTIALS).0;
    let show = Move::ToTab {
        tool: "soften",
        from: None,
        to: "adjust".to_owned(),
    };
    move_in(&mut files, &mut essentials, show, now);
    files.flush();
    let adjust = &written(&folder, ESSENTIALS).order["adjust"];
    assert!(adjust.iter().any(|t| t == "soften"));
}

/// A write reads the file again and applies the moves to it as it is, so a hand edit made
/// meanwhile stays, with what this build does not know: a key, a tool's id.
#[test]
fn a_write_keeps_a_hand_edit() {
    let folder = Folder::new("workspace-hand-edit");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    let edited = "version = 1\ntoolbar = [\"mark\", \"undo\"]\nhidden = [\"bloom\"]\n\
                  [[tabs]]\nid = \"photos\"\nicon = \"folder\"\n\
                  [[tabs]]\nid = \"adjust\"\nicon = \"adjust\"\n\
                  [order]\nphotos = [\"export\", \"collections\"]\n\
                  adjust = [\"future-tool\", \"exposure\", \"white_balance\"]\n";
    std::fs::write(folder.0.join("complete.toml"), edited).unwrap();
    let pin = Move::Pin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    move_in(&mut files, &mut workspace, pin, Instant::now());
    files.flush();
    let text = std::fs::read_to_string(folder.0.join("complete.toml")).unwrap();
    let layout = parsed(&text);
    assert_eq!(layout.tabs.len(), 2, "the hand edit's tabs");
    assert_eq!(
        layout.order["photos"],
        ["export", "collections", "metadata", "styles"]
    );
    // Scopes, which the file names nowhere, is new to it, and pinned as Complete pins it.
    assert_eq!(layout.pinned["adjust"], ["scopes", "exposure"]);
    assert_eq!(layout.order["adjust"][0], "future-tool");
    assert!(layout.hidden.iter().any(|t| t == "bloom"));
    let table: Table = text.parse().unwrap();
    assert_eq!(table["toolbar"].as_array().map(Vec::len), Some(2));
}

/// A built-in workspace's first write, from a move, names no `icon` for its tabs, each
/// shown with the icon the build gives its id, so a later build's new icon reaches it.
#[test]
fn a_built_in_s_first_write_names_no_tab_icon() {
    for id in builtin_ids() {
        let folder = Folder::new(&format!("workspace-icons-{id}"));
        let mut files = Files::new(folder.0.clone());
        let (mut workspace, _) = Workspaces::builtin().open(id);
        let hide = hiding(&workspace, "undo");
        move_in(&mut files, &mut workspace, hide, Instant::now());
        files.flush();
        let layout = written(&folder, id);
        let defaults = Layout::defaults(id).expect("built in");
        assert_eq!(tab_ids(&layout), tab_ids(&defaults), "{id}");
        assert!(layout.tabs.iter().all(|tab| tab.icon.is_none()), "{id}");
        let text = std::fs::read_to_string(folder.0.join(format!("{id}.toml"))).unwrap();
        assert!(!text.contains("icon ="), "{id}: {text}");
        // Each tab shows what a build gives its id: the bundled file's icon.
        let (read, warnings) = Workspace::open(Some(&folder.0), id);
        assert!(warnings.is_empty(), "{id}: {warnings:?}");
        for entry in &defaults.tabs {
            let given = entry.icon.as_deref().and_then(icon).expect("an icon");
            assert_eq!(shown_tab(&read, &entry.id).icon, given, "{id} {}", entry.id);
        }
    }
}

/// An `icon` a person writes by hand for a known tab in a built-in's file is kept by a later
/// write and shown, over the bundled one; the tabs it names none for show the bundled file's.
#[test]
fn a_hand_written_tab_icon_is_kept_by_a_write() {
    let folder = Folder::new("workspace-icon-kept");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    let hide = hiding(&workspace, "undo");
    move_in(&mut files, &mut workspace, hide, Instant::now());
    files.write_now();
    files.wait();
    // The person gives Photos another icon, by hand.
    let file = folder.0.join("complete.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("icon ="), "{text}");
    let at = text.find("id = \"photos\"").expect("the Photos tab");
    let end = at + "id = \"photos\"".len();
    let edited = format!("{}\nicon = \"folder\"{}", &text[..end], &text[end..]);
    std::fs::write(&file, edited).unwrap();
    let pin = Move::Pin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    move_in(&mut files, &mut workspace, pin, Instant::now());
    files.flush();
    let layout = written(&folder, COMPLETE);
    for entry in &layout.tabs {
        let hand = (entry.id == "photos").then_some("folder");
        assert_eq!(entry.icon.as_deref(), hand, "{}", entry.id);
    }
    let (read, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(shown_tab(&read, "photos").icon, Icon::Folder);
    assert_eq!(shown_tab(&read, "geometry").icon, Icon::Compass);
}

/// A newer build's file is never written: a workspace read from one takes no move, and one
/// that became a newer build's since it was read is left as it is.
#[test]
fn a_newer_build_s_file_is_never_overwritten() {
    let folder = Folder::new("workspace-newer-write");
    let newer = "version = 2\n[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    let file = folder.0.join("complete.toml");
    std::fs::write(&file, newer).unwrap();
    let (mut workspace, _) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(workspace.newer);
    let mut files = Files::new(folder.0.clone());
    let hide = Move::Hide {
        tool: "collections",
    };
    move_in(&mut files, &mut workspace, hide.clone(), Instant::now());
    files.flush();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
    // Read as this build's, then replaced by a newer build's.
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    move_in(&mut files, &mut workspace, hide, Instant::now());
    files.flush();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
}

/// A person's own workspace whose file is gone since read is not written again; a
/// built-in's damaged since is set aside and written from its bundled file, and one deleted
/// by hand is written from its bundled file too, the moves not yet written applied, as if
/// it had never been written.
#[test]
fn a_file_gone_or_damaged_since_read() {
    let folder = Folder::new("workspace-gone");
    let hide = [Move::Hide { tool: "grain" }];
    let own = folder.0.join("portraits.toml");
    let mut kept = files::Kept::default();
    let wrote = files::write(&own, "portraits", false, &hide, &mut kept).unwrap();
    assert_eq!(wrote, files::Wrote::Left);
    assert!(!own.exists());
    let default = folder.0.join("complete.toml");
    std::fs::write(&default, "[[").unwrap();
    let mut kept = files::Kept::default();
    assert_eq!(
        files::write(&default, COMPLETE, true, &hide, &mut kept).unwrap(),
        files::Wrote::Written
    );
    assert!(folder.0.join("complete.toml.bak").exists());
    let layout = written(&folder, COMPLETE);
    assert!(layout.hidden.iter().any(|t| t == "grain"));
    assert_eq!(tab_ids(&layout), tab_ids(&default_layout()));
    // Deleted by hand: the bundled file, with the next move alone.
    std::fs::remove_file(&default).unwrap();
    let pin = [Move::Pin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    }];
    assert_eq!(
        files::write(&default, COMPLETE, true, &pin, &mut kept).unwrap(),
        files::Wrote::Written
    );
    let layout = written(&folder, COMPLETE);
    assert!(!layout.hidden.iter().any(|t| t == "grain"));
    assert_eq!(layout.pinned["adjust"], ["scopes", "exposure"]);
}

/// A damaged file set aside, then a write that fails, keeps the moves: the retry finds no
/// file and writes it from what was set in its place, a person's own included.
#[test]
fn a_failed_write_after_a_set_aside_is_tried_again() {
    let folder = Folder::new("workspace-retry");
    let file = folder.0.join("portraits.toml");
    let own = "name = \"Portraits\"\n[[tabs]]\nid = \"skin\"\n[order]\nskin = [\"exposure\"]\n";
    std::fs::write(&file, own).unwrap();
    let mut kept = files::Kept::default();
    let pin = [Move::Pin {
        tool: "exposure",
        tab: "skin".to_owned(),
    }];
    assert_eq!(
        files::write(&file, "portraits", false, &pin, &mut kept).unwrap(),
        files::Wrote::Written
    );
    std::fs::write(&file, "[[").unwrap();
    let hide = [Move::Hide { tool: "grain" }];
    files::fail_next_write(&file);
    assert!(files::write(&file, "portraits", false, &hide, &mut kept).is_err());
    assert!(!file.exists() && kept.set_aside);
    assert_eq!(
        files::write(&file, "portraits", false, &hide, &mut kept).unwrap(),
        files::Wrote::Written
    );
    let layout = written(&folder, "portraits");
    assert_eq!(layout.name.as_deref(), Some("Portraits"));
    assert_eq!(layout.pinned["skin"], ["exposure"]);
    assert!(layout.hidden.iter().any(|t| t == "grain"));
    assert!(!kept.set_aside);
}

/// A file that lists no tab when it is written, perhaps for a moment as a person edits
/// it, is left as it is, and its moves are kept to try again: with its tabs back, a retry
/// with no other move writes them.
#[test]
fn a_file_listing_no_tab_at_the_write_is_tried_again() {
    let folder = Folder::new("workspace-no-tab-write");
    let file = folder.0.join("complete.toml");
    let edited = "name = \"x\"\n";
    std::fs::write(&file, edited).unwrap();
    let mut kept = files::Kept::default();
    let hide = [Move::Hide { tool: "grain" }];
    assert!(files::write(&file, COMPLETE, true, &hide, &mut kept).is_err());
    assert_eq!(std::fs::read_to_string(&file).unwrap(), edited);
    // Through the writer: kept, then written once the tabs are back.
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    move_in(
        &mut files,
        &mut workspace,
        Move::Hide { tool: "grain" },
        Instant::now(),
    );
    files.write_now();
    files.wait();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), edited);
    std::fs::write(
        &file,
        "[[tabs]]\nid = \"effects\"\n[order]\neffects = [\"grain\"]\n",
    )
    .unwrap();
    files.write_now();
    files.wait();
    assert!(
        written(&folder, COMPLETE)
            .hidden
            .iter()
            .any(|t| t == "grain")
    );
}

/// Written, each list's items one a line, so a person edits them by hand.
#[test]
fn a_written_file_lists_one_item_a_line() {
    let folder = Folder::new("workspace-pretty");
    let file = folder.0.join("complete.toml");
    let hide = [Move::Hide { tool: "grain" }, Move::Hide { tool: "bloom" }];
    assert_eq!(
        files::write(&file, COMPLETE, true, &hide, &mut files::Kept::default()).unwrap(),
        files::Wrote::Written
    );
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(
            "hidden = [\n    \"tones\",\n    \"info\",\n    \"grain\",\n    \"bloom\",\n]"
        ),
        "{text}"
    );
    assert!(text.contains("seen = [\n    \""), "{text}");
}

/// A move to a tab a hand edit took away since moves nothing, the tool staying in its
/// tab; nor does one to a tab past the twelfth.
#[test]
fn a_move_to_a_tab_gone_since_moves_nothing() {
    let workspace = complete_workspace();
    let known = known();
    let mut layout = workspace.layout.settled(&workspace.shown, &known);
    layout.tabs.retain(|tab| tab.id != "raw");
    let change = to_tab("vignetting", "effects", "raw");
    assert!(!layout.apply(&change, &known));
    assert!(layout.order["effects"].iter().any(|t| t == "vignetting"));
}

/// A processing tool moved to a tab with no processing tool lands before Export, the
/// Photos tab's last (decision 90), never after it.
#[test]
fn a_processing_tool_lands_before_export() {
    let mut workspace = complete_workspace();
    moved(&mut workspace, to_tab("vignetting", "effects", "photos"));
    let photos = &shown_tab(&workspace, "photos").order;
    assert_eq!(photos.last(), Some(&EXPORT));
    let at = |id| photos.iter().position(|t| *t == id).unwrap();
    assert!(at("vignetting") < at(EXPORT));
}

/// A tab the person emptied of every tool but Scopes cannot be chosen until it holds one
/// again, but takes a tool moved or shown there; one still to come, as Detail, takes none.
#[test]
fn an_emptied_tab_takes_a_tool_back() {
    let mut workspace = complete_workspace();
    for tool in shown_tab(&workspace, "effects").order.clone() {
        moved(&mut workspace, Move::Hide { tool });
    }
    let effects = workspace.position("effects").unwrap();
    let detail = workspace.position("detail").unwrap();
    assert!(!workspace.tabs()[effects].enabled());
    let receiving = workspace.receiving();
    assert!(receiving[effects] && !receiving[detail]);
    assert_eq!(workspace.show_in("grain"), Some(effects));
    let show = Move::ToTab {
        tool: "grain",
        from: None,
        to: "effects".to_owned(),
    };
    moved(&mut workspace, show);
    assert!(workspace.tabs()[effects].enabled());
}

/// Add Tool ▸ lists every tool of the Tools panel a tab does not hold, each once, none of
/// its own: those in other tabs first, by the tab holding them, then the hidden ones, each
/// group in Find Tool…'s order; an emptied tab lists them too, one still to come nothing
/// (decision 96).
#[test]
fn add_tool_lists_every_tool_not_in_the_tab_hidden_ones_last() {
    let mut workspace = complete_workspace();
    moved(&mut workspace, Move::Hide { tool: "vignetting" });
    moved(&mut workspace, Move::Hide { tool: "grain" });
    let effects = workspace.position("effects").unwrap();
    let listed = workspace.addable(effects, None).unwrap();
    let ids: Vec<&str> = listed.iter().map(|(tool, _)| *tool).collect();
    let tab = &workspace.tabs()[effects];
    let mut expected: Vec<&str> = known().into_iter().filter(|t| !tab.holds(t)).collect();
    expected.sort_by_key(|id| {
        let at = workspace.holding(id).unwrap_or(usize::MAX);
        (at, hidden_order(id))
    });
    assert_eq!(ids, expected);
    assert!(ids.iter().all(|tool| !tab.holds(tool)));
    for (tool, at) in &listed {
        assert_eq!(*at, workspace.holding(tool), "{tool}");
    }
    // The hidden ones last, in pipeline order.
    let hidden: Vec<&str> = (listed.iter())
        .skip_while(|(_, at)| at.is_some())
        .map(|(tool, at)| {
            assert!(at.is_none(), "{tool}");
            *tool
        })
        .collect();
    let mut all = ["tones", "grain", "vignetting", crate::info::ID];
    all.sort_by_key(|id| hidden_order(id));
    assert_eq!(hidden, all);
    // Emptied, Effects lists them all; Detail, still to come, takes none.
    for tool in shown_tab(&workspace, "effects").order.clone() {
        moved(&mut workspace, Move::Hide { tool });
    }
    let emptied = workspace.addable(effects, None).unwrap();
    assert!(emptied.iter().any(|(tool, _)| *tool == "vignetting"));
    let detail = workspace.position("detail").unwrap();
    assert_eq!(workspace.addable(detail, None), None);
}

/// A tool in several tabs, as Scopes, is listed under the tab shown where that holds it,
/// the tab its move takes it from, else under the first tab holding it (decision 96).
#[test]
fn add_tool_lists_a_tool_in_several_tabs_under_the_tab_it_leaves() {
    let workspace = complete_workspace();
    let photos = workspace.position("photos").unwrap();
    let effects = workspace.position("effects").unwrap();
    assert!(workspace.tabs()[effects].holds(SCOPES));
    let first = workspace.holding(SCOPES);
    assert_ne!(first, Some(effects));
    let under = |shown| {
        let listed = workspace.addable(photos, shown).unwrap();
        listed
            .into_iter()
            .find(|(tool, _)| *tool == SCOPES)
            .unwrap()
            .1
    };
    assert_eq!(under(Some(effects)), Some(effects));
    assert_eq!(under(None), first);
    assert_eq!(under(Some(photos)), first);
}

/// A workspace whose file a newer build wrote stays known as one through a move and a
/// switch back, so its file is never written.
#[test]
fn a_newer_build_s_workspace_stays_newer_through_a_move() {
    let folder = Folder::new("workspace-newer-move");
    let newer = "version = 2\n[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"export\"]\n";
    std::fs::write(folder.0.join("complete.toml"), newer).unwrap();
    let (mut workspaces, _) = Workspaces::read(Some(&folder.0));
    let (mut workspace, _) = workspaces.open(COMPLETE);
    assert!(workspace.newer);
    moved(
        &mut workspace,
        Move::Hide {
            tool: "collections",
        },
    );
    assert!(workspace.newer);
    workspaces.keep(&workspace);
    let (again, _) = workspaces.open(COMPLETE);
    assert!(again.newer);
    assert!(again.hides("collections"));
}

/// Moving a tool up or down swaps it with its known neighbour; an id this build does not
/// know stays after the tool it followed, so a write keeps it there.
#[test]
fn up_and_down_keep_unknown_ids_by_their_neighbours() {
    let mut layout = parsed(
        "[[tabs]]\nid = \"adjust\"\n\
         [order]\nadjust = [\"exposure\", \"future-tool\", \"white_balance\"]\n",
    );
    let up = Move::Up {
        tool: "white_balance",
        tab: "adjust".to_owned(),
    };
    assert!(layout.apply(&up, &known()));
    assert_eq!(
        layout.order["adjust"],
        ["white_balance", "exposure", "future-tool"]
    );
    let down = Move::Down {
        tool: "white_balance",
        tab: "adjust".to_owned(),
    };
    assert!(layout.apply(&down, &known()));
    assert_eq!(
        layout.order["adjust"],
        ["exposure", "future-tool", "white_balance"]
    );
}

/// A utility moved into a tab, or a tool unpinned, goes to the top of the scrolling list
/// after the ids this build does not know that start it, so those stay first.
#[test]
fn the_top_is_after_leading_unknown_ids() {
    let text = "[[tabs]]\nid = \"adjust\"\n[[tabs]]\nid = \"photos\"\n\
                [pinned]\nadjust = [\"scopes\"]\n\
                [order]\nadjust = [\"future-first\", \"exposure\"]\n\
                photos = [\"collections\", \"export\"]\n";
    let mut layout = parsed(text);
    let unpin = Move::Unpin {
        tool: SCOPES,
        tab: "adjust".to_owned(),
    };
    assert!(layout.apply(&unpin, &known()));
    assert_eq!(layout.order["adjust"], ["future-first", SCOPES, "exposure"]);
    let mut layout = parsed(text);
    assert!(layout.apply(&to_tab("collections", "photos", "adjust"), &known()));
    assert_eq!(
        layout.order["adjust"],
        ["future-first", "collections", "exposure"]
    );
}

/// The tabs a move may go to are those shown as `resolve` works them out: a tab listed
/// twice counts once, so a tab after twelve copies of another is still shown.
#[test]
fn a_tab_listed_twice_counts_once_for_a_move() {
    let mut text: String = "[[tabs]]\nid = \"photos\"\n".repeat(12);
    text.push_str(
        "[[tabs]]\nid = \"adjust\"\n\
         [order]\nphotos = [\"collections\", \"export\", \"grain\"]\nadjust = [\"exposure\"]\n",
    );
    let mut layout = parsed(&text);
    let (shown, _) = resolve(&layout, &[&default_layout()], &known());
    assert!(shown.tabs.iter().any(|tab| tab.id == "adjust"));
    assert!(layout.apply(&to_tab("grain", "photos", "adjust"), &known()));
    assert!(layout.order["adjust"].iter().any(|t| t == "grain"));
}

/// A move to a tab replayed on a file a hand edit changed: where the edit put the tool in
/// another tab, the move is skipped, so it never sits in two; where the edit hid it, the
/// move shows it, placed once.
#[test]
fn a_replayed_move_whose_tool_moved_by_hand_is_skipped() {
    let workspace = complete_workspace();
    let known = known();
    let settled = workspace.layout.settled(&workspace.shown, &known);
    let change = to_tab("grain", "effects", "photos");
    // Moved by hand to Adjust.
    let mut moved = settled.clone();
    moved
        .order
        .get_mut("effects")
        .unwrap()
        .retain(|t| t != "grain");
    moved
        .order
        .get_mut("adjust")
        .unwrap()
        .push("grain".to_owned());
    assert!(!moved.apply(&change, &known));
    let holding: Vec<&String> = (moved.order.iter())
        .filter(|(_, list)| list.iter().any(|t| t == "grain"))
        .map(|(tab, _)| tab)
        .collect();
    assert_eq!(holding, ["adjust"]);
    // Hidden by hand.
    let mut hidden = settled;
    hidden
        .order
        .get_mut("effects")
        .unwrap()
        .retain(|t| t != "grain");
    hidden.hidden.push("grain".to_owned());
    assert!(hidden.apply(&change, &known));
    assert!(hidden.order["photos"].iter().any(|t| t == "grain"));
    assert!(!hidden.hidden.iter().any(|t| t == "grain"));
}

/// Remove Tool takes a tool out of every tab the workspace lists, one past the twelfth
/// included, and leaves a list for a tab id it lacks as it is (decision 96).
#[test]
fn hide_leaves_the_lists_of_tabs_the_workspace_lacks() {
    let mut text: String = (1..=13)
        .map(|n| format!("[[tabs]]\nid = \"tab-{n}\"\n"))
        .collect();
    text.push_str(
        "[order]\ntab-1 = [\"grain\", \"exposure\"]\ntab-13 = [\"grain\"]\n\
         elsewhere = [\"grain\"]\n",
    );
    let mut layout = parsed(&text);
    assert!(layout.apply(&Move::Hide { tool: "grain" }, &known()));
    assert_eq!(layout.order["tab-1"], ["exposure"]);
    assert!(!layout.order.contains_key("tab-13"));
    assert_eq!(layout.order["elsewhere"], ["grain"]);
    assert!(layout.hidden.iter().any(|t| t == "grain"));
}

/// A write leaves the lists for a tab id the file lacks as they are, in `[pinned]` and
/// `[order]`, an item this build skips included.
#[test]
fn a_write_keeps_the_lists_of_tabs_the_file_lacks_as_written() {
    let folder = Folder::new("workspace-undeclared-lists");
    let file = folder.0.join("portraits.toml");
    let own = "[[tabs]]\nid = \"skin\"\n\
               [pinned]\nskin = [\"scopes\"]\nelsewhere = [\"grain\", 42]\n\
               [order]\nskin = [\"exposure\", \"grain\"]\nelsewhere = [\"bloom\", 7]\n";
    std::fs::write(&file, own).unwrap();
    let hide = [Move::Hide { tool: "grain" }];
    let wrote = files::write(
        &file,
        "portraits",
        false,
        &hide,
        &mut files::Kept::default(),
    );
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    let table: Table = std::fs::read_to_string(&file).unwrap().parse().unwrap();
    let list = |key: &str, tab: &str| table[key][tab].as_array().cloned().unwrap();
    assert_eq!(
        list("pinned", "elsewhere"),
        [Value::from("grain"), 42.into()]
    );
    assert_eq!(list("order", "elsewhere"), [Value::from("bloom"), 7.into()]);
    assert!(!list("order", "skin").contains(&Value::from("grain")));
}

/// A write that failed is tried again on a switch with no new move, at once, not only at
/// the next move or on exit.
#[test]
fn a_switch_tries_a_failed_write_again() {
    let folder = Folder::new("workspace-switch-retry");
    let file = folder.0.join("complete.toml");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    files::fail_next_write(&file);
    let hide = Move::Hide { tool: "grain" };
    move_in(&mut files, &mut workspace, hide, Instant::now());
    files.write_now();
    // The failed write is tried, and leaves no file.
    let deadline = Instant::now() + Duration::from_secs(10);
    while files::FAIL.lock().unwrap().contains(&file) {
        assert!(Instant::now() < deadline, "the write was never tried");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(!file.exists());
    // A switch, nothing moved: written.
    files.write_now();
    while !file.exists() {
        assert!(Instant::now() < deadline, "the write was never tried again");
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        written(&folder, COMPLETE)
            .hidden
            .iter()
            .any(|t| t == "grain")
    );
}

/// A file a person puts in the place of one set aside, even one this build never writes,
/// ends the set-aside: deleted after, a person's own workspace is gone, never written again.
#[test]
fn a_file_put_in_the_place_of_one_set_aside_ends_it() {
    let folder = Folder::new("workspace-set-aside-replaced");
    let file = folder.0.join("portraits.toml");
    let own = "name = \"Portraits\"\n[[tabs]]\nid = \"skin\"\n[order]\nskin = [\"exposure\"]\n";
    std::fs::write(&file, own).unwrap();
    let mut kept = files::Kept::default();
    let hide = [Move::Hide { tool: "grain" }];
    let wrote = files::write(&file, "portraits", false, &hide, &mut kept);
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    std::fs::write(&file, "[[").unwrap();
    files::fail_next_write(&file);
    assert!(files::write(&file, "portraits", false, &hide, &mut kept).is_err());
    assert!(kept.set_aside);
    let newer = "version = 2\n[[tabs]]\nid = \"skin\"\n";
    std::fs::write(&file, newer).unwrap();
    let wrote = files::write(&file, "portraits", false, &hide, &mut kept);
    assert_eq!(wrote.unwrap(), files::Wrote::Newer);
    assert!(!kept.set_aside);
    std::fs::remove_file(&file).unwrap();
    let wrote = files::write(&file, "portraits", false, &hide, &mut kept);
    assert_eq!(wrote.unwrap(), files::Wrote::Left);
    assert!(!file.exists());
}

/// Replayed on a file whose Effects tab a hand edit took away, keeping its lists: a move
/// within Effects or pinning there does nothing, and those lists are never changed; a move
/// of a tool only that list holds still reaches a tab shown, the list left as it is.
#[test]
fn a_tab_the_file_no_longer_lists_is_no_move_s_source() {
    let workspace = complete_workspace();
    let known = known();
    let mut layout = workspace.layout.settled(&workspace.shown, &known);
    layout.tabs.retain(|tab| tab.id != "effects");
    let effects = layout.order["effects"].clone();
    let tab = || "effects".to_owned();
    for change in [
        Move::Up {
            tool: "grain",
            tab: tab(),
        },
        Move::Down {
            tool: "vignetting",
            tab: tab(),
        },
        Move::Pin {
            tool: "grain",
            tab: tab(),
        },
        Move::Unpin {
            tool: SCOPES,
            tab: tab(),
        },
    ] {
        assert!(!layout.apply(&change, &known), "{change:?}");
    }
    assert!(layout.apply(&to_tab("grain", "effects", "photos"), &known));
    assert_eq!(layout.order["effects"], effects);
    assert!(layout.order["photos"].iter().any(|t| t == "grain"));
}

/// Pin Tool and Unpin Tool take away the list the tool left only where the move emptied
/// it: an empty list of a tab the workspace lacks stays.
#[test]
fn pinning_leaves_other_empty_lists() {
    let mut layout = parsed(
        "[[tabs]]\nid = \"adjust\"\n\
         [order]\nadjust = [\"exposure\"]\nelsewhere = []\n",
    );
    let pin = Move::Pin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    assert!(layout.apply(&pin, &known()));
    assert!(!layout.order.contains_key("adjust"));
    assert_eq!(layout.order["elsewhere"], Vec::<String>::new());
    let unpin = Move::Unpin {
        tool: "exposure",
        tab: "adjust".to_owned(),
    };
    assert!(layout.apply(&unpin, &known()));
    assert!(!layout.pinned.contains_key("adjust"));
    assert_eq!(layout.order["elsewhere"], Vec::<String>::new());
}

/// The writer tells the app of a newer build's file and wakes it, so a window at rest
/// takes it in at once: the delivery, with no wait.
#[test]
fn the_writer_wakes_the_app_with_a_newer_file() {
    let folder = Folder::new("workspace-wake");
    let (woken, wake) = std::sync::mpsc::channel();
    let mut files = Files::waking(folder.0.clone(), move || _ = woken.send(()));
    let newer = "version = 2\n[[tabs]]\nid = \"photos\"\n";
    std::fs::write(folder.0.join("complete.toml"), newer).unwrap();
    let mut workspace = complete_workspace();
    move_in(
        &mut files,
        &mut workspace,
        Move::Hide { tool: "grain" },
        Instant::now(),
    );
    files.write_now();
    wake.recv_timeout(Duration::from_secs(10)).expect("woken");
    assert_eq!(files.newer(), [COMPLETE]);
    assert!(files.newer().is_empty());
}

/// A processing tool lands after the one before it in the pipeline and the ids this build
/// does not know that follow that one, which stay with it; still never after Export.
#[test]
fn a_tool_lands_after_its_neighbour_s_unknown_ids() {
    let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
    let known = known();
    let list = ids(&["demosaic", "future-tool"]);
    assert_eq!(landing(&list, "vignetting", &known), 2);
    let list = ids(&["demosaic", "future-tool", EXPORT]);
    assert_eq!(landing(&list, "vignetting", &known), 2);
    let list = ids(&["demosaic", EXPORT, "future-tool"]);
    assert_eq!(landing(&list, "vignetting", &known), 1);
}

/// Once a write finds a workspace's file a newer build's, the writer writes it no more
/// this run, a save asked before the app knew included, even where a file this build
/// writes is put back meanwhile; another workspace's still saves.
#[test]
fn a_newer_file_is_never_written_again_this_run() {
    let folder = Folder::new("workspace-newer-dropped");
    let file = folder.0.join("complete.toml");
    let newer = "version = 2\n[[tabs]]\nid = \"photos\"\n";
    std::fs::write(&file, newer).unwrap();
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    move_in(
        &mut files,
        &mut workspace,
        Move::Hide { tool: "grain" },
        Instant::now(),
    );
    files.write_now();
    files.wait();
    assert_eq!(files.newer(), [COMPLETE]);
    let restored = "version = 1\n[[tabs]]\nid = \"effects\"\n[order]\neffects = [\"grain\"]\n";
    std::fs::write(&file, restored).unwrap();
    move_in(
        &mut files,
        &mut workspace,
        Move::Hide { tool: "bloom" },
        Instant::now(),
    );
    let mut essentials = Workspaces::builtin().open(ESSENTIALS).0;
    let show = Move::ToTab {
        tool: "soften",
        from: None,
        to: "adjust".to_owned(),
    };
    move_in(&mut files, &mut essentials, show, Instant::now());
    files.write_now();
    files.wait();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), restored);
    let adjust = &written(&folder, ESSENTIALS).order["adjust"];
    assert!(adjust.iter().any(|t| t == "soften"));
}

/// Taking a tool out removes only the lists it empties: a list already empty in the file
/// stays as it is.
#[test]
fn taking_a_tool_out_leaves_lists_empty_before() {
    let mut text: String = (1..=13)
        .map(|n| format!("[[tabs]]\nid = \"tab-{n}\"\n"))
        .collect();
    text.push_str("[order]\ntab-1 = [\"grain\"]\ntab-13 = []\n");
    let mut layout = parsed(&text);
    assert!(layout.apply(&Move::Hide { tool: "grain" }, &known()));
    assert!(!layout.order.contains_key("tab-1"));
    assert_eq!(layout.order["tab-13"], Vec::<String>::new());
}

/// A person's own workspace set aside as damaged, with nothing written of it this run and
/// no defaults to write instead, keeps its moves: a valid file put back takes them.
#[test]
fn a_damaged_own_workspace_keeps_its_moves_for_a_file_put_back() {
    let folder = Folder::new("workspace-damaged-own");
    let file = folder.0.join("portraits.toml");
    std::fs::write(&file, "[[").unwrap();
    let mut kept = files::Kept::default();
    let hide = [Move::Hide { tool: "grain" }];
    assert!(files::write(&file, "portraits", false, &hide, &mut kept).is_err());
    assert!(kept.set_aside && !file.exists());
    // Still nothing to write: kept again.
    assert!(files::write(&file, "portraits", false, &hide, &mut kept).is_err());
    let own = "name = \"Portraits\"\n[[tabs]]\nid = \"skin\"\n[order]\nskin = [\"exposure\"]\n";
    std::fs::write(&file, own).unwrap();
    let wrote = files::write(&file, "portraits", false, &hide, &mut kept);
    assert_eq!(wrote.unwrap(), files::Wrote::Written);
    let layout = written(&folder, "portraits");
    assert!(layout.hidden.iter().any(|t| t == "grain"));
    assert_eq!(layout.name.as_deref(), Some("Portraits"));
}

/// The Toolbar's list without `id`, as the toolbar menu's Hide makes it: the list as the
/// workspace holds it, ids this build does not know in their places (decision 92).
fn hiding(workspace: &Workspace, id: &str) -> Move {
    let list = workspace.toolbar().iter().filter(|item| *item != id);
    Move::Toolbar(list.cloned().collect())
}

/// A Toolbar change to a built-in workspace writes its file in the user data folder from
/// its bundled one, the id gone, its tabs as bundled but for their icons; read back at the next start, the
/// Toolbar is the same. The bundled list is unchanged, and so is a second write of it.
#[test]
fn a_toolbar_change_writes_a_built_in_s_file_from_its_bundled_one() {
    let folder = Folder::new("workspace-toolbar-built-in");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    let hide = hiding(&workspace, "undo");
    move_in(&mut files, &mut workspace, hide, Instant::now());
    let without: Vec<&str> = TOOLBAR.into_iter().filter(|id| *id != "undo").collect();
    assert_eq!(workspace.toolbar(), without);
    files.flush();
    assert_eq!(folder.files(), ["complete.toml"]);
    let layout = written(&folder, COMPLETE);
    assert_eq!(layout.toolbar.as_deref(), Some(&owned(&without)[..]));
    assert_eq!(tab_ids(&layout), tab_ids(&default_layout()));
    let (read, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert_eq!(read.toolbar(), without);
    assert_eq!(
        default_layout().toolbar.as_deref(),
        Some(&owned(&TOOLBAR)[..])
    );
    // The same list again moves nothing.
    let same = Move::Toolbar(read.toolbar().to_vec());
    assert!(!read.clone().apply(&same));
}

/// Owned copies of `ids`, as a file holds them.
fn owned(ids: &[&str]) -> Vec<String> {
    ids.iter().map(|id| (*id).to_owned()).collect()
}

/// Two workspaces keep two lists, each in its own file.
#[test]
fn two_workspaces_keep_two_toolbars() {
    let folder = Folder::new("workspace-toolbar-two");
    let mut files = Files::new(folder.0.clone());
    let now = Instant::now();
    let mut default = complete_workspace();
    let mut essentials = Workspaces::builtin().open(ESSENTIALS).0;
    let hide = hiding(&default, "reset");
    move_in(&mut files, &mut default, hide, now);
    let hide = hiding(&essentials, "jobs");
    move_in(&mut files, &mut essentials, hide, now);
    files.flush();
    let (workspaces, _) = Workspaces::read(Some(&folder.0));
    let default = workspaces.open(COMPLETE).0;
    let essentials = workspaces.open(ESSENTIALS).0;
    assert!(!default.toolbar().iter().any(|id| id == "reset"));
    assert!(default.toolbar().iter().any(|id| id == "jobs"));
    assert!(!essentials.toolbar().iter().any(|id| id == "jobs"));
    assert!(essentials.toolbar().iter().any(|id| id == "reset"));
}

/// A Toolbar change is written over the file as it is on disk then: a hand edit to its
/// tabs, and a key this build does not know, made while the app runs, stay; ids this build
/// does not know keep their places in the list written.
#[test]
fn a_toolbar_change_keeps_a_hand_edit_and_unknown_ids() {
    let folder = Folder::new("workspace-toolbar-hand-edit");
    let file = folder.0.join("complete.toml");
    let first = "toolbar = [\"import\", \"cull\", \"undo\", \"redo\"]\n\
                 [[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"collections\", \"export\"]\n";
    std::fs::write(&file, first).unwrap();
    let (mut workspace, _) = Workspace::open(Some(&folder.0), COMPLETE);
    let mut files = Files::new(folder.0.clone());
    let edited = "colour = \"amber\"\ntoolbar = [\"import\", \"cull\", \"undo\", \"redo\"]\n\
                  [[tabs]]\nid = \"photos\"\n[[tabs]]\nid = \"skin\"\ntitle = \"Skin\"\n\
                  [order]\nphotos = [\"export\", \"collections\"]\nskin = [\"exposure\"]\n";
    std::fs::write(&file, edited).unwrap();
    let hide = hiding(&workspace, "undo");
    move_in(&mut files, &mut workspace, hide, Instant::now());
    files.flush();
    let text = std::fs::read_to_string(&file).unwrap();
    let layout = parsed(&text);
    assert_eq!(
        layout.toolbar.as_deref(),
        Some(&owned(&["import", "cull", "redo"])[..])
    );
    assert_eq!(layout.tabs.len(), 2, "the hand edit's tabs");
    assert_eq!(
        layout.order["photos"],
        ["export", "collections", "metadata", "styles"]
    );
    assert_eq!(layout.order["skin"], ["exposure"]);
    let table: Table = text.parse().unwrap();
    assert_eq!(table["colour"].as_str(), Some("amber"));
}

/// Only a Toolbar change writes `toolbar`: a tab move leaves a file's missing list missing,
/// a built-in's first write from its bundled file included, so each follows its defaults'
/// list as later builds change it (decision 92).
#[test]
fn a_tab_move_leaves_a_file_s_missing_list_missing() {
    let folder = Folder::new("workspace-toolbar-lacked");
    let own = "[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"collections\", \"export\"]\n";
    std::fs::write(folder.0.join("portraits.toml"), own).unwrap();
    let (mut portraits, _) = Workspace::open(Some(&folder.0), "portraits");
    let mut default = complete_workspace();
    let mut files = Files::new(folder.0.clone());
    let down = Move::Down {
        tool: "collections",
        tab: "photos".to_owned(),
    };
    move_in(&mut files, &mut portraits, down, Instant::now());
    let hide = Move::Hide { tool: "grain" };
    move_in(&mut files, &mut default, hide, Instant::now());
    files.flush();
    for id in ["portraits", COMPLETE] {
        assert_eq!(written(&folder, id).toolbar, None, "{id}");
        let (read, _) = Workspace::open(Some(&folder.0), id);
        assert_eq!(read.toolbar(), TOOLBAR, "{id}");
    }
}

/// Reset Toolbar takes the file's `toolbar` list out and leaves the rest as the file has
/// it, a key this build does not know included, the tabs showing what they showed; the
/// Toolbar shows the default again, a hidden item back, read back at the next start too.
/// A built-in with no file keeps no list, and a reset of one with none moves nothing
/// (decision 92).
#[test]
fn reset_toolbar_takes_the_file_s_list_out_and_keeps_the_rest() {
    assert!(!complete_workspace().keeps_toolbar());
    assert!(!complete_workspace().apply(&Move::ResetToolbar));
    let folder = Folder::new("workspace-toolbar-reset");
    let file = folder.0.join("complete.toml");
    let own = "colour = \"amber\"\ntoolbar = [\"import\", \"cull\", \"redo\"]\n\
               hidden = [\"grain\"]\n[[tabs]]\nid = \"photos\"\n\
               [order]\nphotos = [\"export\", \"collections\"]\n";
    std::fs::write(&file, own).unwrap();
    let (mut workspace, _) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(workspace.keeps_toolbar());
    assert!(!workspace.toolbar().iter().any(|id| id == "undo"));
    let (tabs, hidden) = (workspace.shown.tabs.clone(), workspace.shown.hidden.clone());
    let mut files = Files::new(folder.0.clone());
    move_in(
        &mut files,
        &mut workspace,
        Move::ResetToolbar,
        Instant::now(),
    );
    assert!(!workspace.keeps_toolbar());
    assert_eq!(workspace.toolbar(), TOOLBAR);
    files.flush();
    let text = std::fs::read_to_string(&file).unwrap();
    let table: Table = text.parse().unwrap();
    assert!(table.get("toolbar").is_none(), "{text}");
    assert_eq!(table["colour"].as_str(), Some("amber"));
    assert_eq!(
        parsed(&text).order["photos"],
        ["export", "collections", "metadata", "styles"]
    );
    let (read, warnings) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(warnings.is_empty(), "{warnings:?}");
    assert!(!read.keeps_toolbar());
    assert_eq!(read.toolbar(), TOOLBAR);
    assert_eq!((read.shown.tabs, read.shown.hidden), (tabs, hidden));
}

/// A newer build's file takes no Toolbar change.
#[test]
fn a_newer_build_s_toolbar_is_never_written() {
    let folder = Folder::new("workspace-toolbar-newer");
    let newer = "version = 2\ntoolbar = [\"undo\"]\n[[tabs]]\nid = \"photos\"\n";
    let file = folder.0.join("complete.toml");
    std::fs::write(&file, newer).unwrap();
    let (mut workspace, _) = Workspace::open(Some(&folder.0), COMPLETE);
    assert!(workspace.newer);
    let mut files = Files::new(folder.0.clone());
    move_in(
        &mut files,
        &mut workspace,
        Move::Toolbar(Vec::new()),
        Instant::now(),
    );
    files.flush();
    assert_eq!(std::fs::read_to_string(&file).unwrap(), newer);
}

/// A Toolbar change that fails to write is kept and written with the next write.
#[test]
fn a_failed_toolbar_write_is_tried_again() {
    let folder = Folder::new("workspace-toolbar-failed");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    let file = folder.0.join("complete.toml");
    files::fail_next_write(&file);
    let hide = hiding(&workspace, "redo");
    move_in(&mut files, &mut workspace, hide, Instant::now());
    files.flush();
    assert!(
        !files::FAIL.lock().unwrap().contains(&file),
        "it failed once"
    );
    let toolbar = written(&folder, COMPLETE)
        .toolbar
        .expect("a toolbar written");
    assert!(!toolbar.iter().any(|id| id == "redo"), "{toolbar:?}");
}

/// Restore Defaults, deleting a built-in's file, brings the default list back with the
/// default tabs; the list is never a setting of `settings.toml`.
#[test]
fn restoring_the_defaults_brings_the_default_toolbar_back() {
    let folder = Folder::new("workspace-toolbar-restore");
    let mut files = Files::new(folder.0.clone());
    let mut workspace = complete_workspace();
    move_in(
        &mut files,
        &mut workspace,
        Move::Toolbar(Vec::new()),
        Instant::now(),
    );
    files.flush();
    assert!(
        Workspace::open(Some(&folder.0), COMPLETE)
            .0
            .toolbar()
            .is_empty()
    );
    std::fs::remove_file(folder.0.join("complete.toml")).unwrap();
    let (restored, _) = Workspace::open(Some(&folder.0), COMPLETE);
    assert_eq!(restored.toolbar(), TOOLBAR);
    assert_eq!(restored.shown, complete_workspace().shown);
    let schema: Table = include_str!("../../../../data/settings.schema.toml")
        .parse()
        .unwrap();
    let toolbar = schema["toolbar"]
        .as_table()
        .expect("the toolbar's settings");
    for (key, setting) in toolbar {
        let kind = setting.get("kind").and_then(toml::Value::as_str);
        assert_ne!(kind, Some("list"), "toolbar.{key}");
    }
}

/// Decisions 86 and 90: each tool lives in one place. Every built-in workspace, its Hidden
/// tab and Find Tool…'s list hold only the Tools panel's tools, and the Import sheet's
/// column only Import; every move given the Import tool, a drag's, Move Tool to Tab's or a
/// drop on a tab's icon, leaves the Tools panel as it was; and a workspace's file naming
/// it skips it.
#[test]
fn each_tool_lives_in_one_place_and_import_never_in_the_tools_panel() {
    use apertrust_tools::Lives;
    use apertrust_tools::utility::{UTILITIES, import};
    let lives = |id: &str| {
        let tools = apertrust_tools::TOOLS.iter().map(|t| t.definition().tool);
        let mut every = tools.chain(UTILITIES.iter().map(|u| u.tool));
        every.find(|tool| tool.id == id).map(|tool| tool.lives)
    };
    let in_sheet: Vec<&str> = (UTILITIES.iter())
        .filter(|u| u.tool.lives == Lives::ImportSheet)
        .map(|u| u.tool.id)
        .collect();
    assert_eq!(in_sheet, [import::ID]);
    let panel = known();
    assert!(!panel.contains(&import::ID));
    assert!(panel.iter().all(|id| lives(id) == Some(Lives::ToolsPanel)));
    let found = crate::find::Index::new(&Translator::new(Locale::EnGb));
    assert!(!found.ids().any(|id| id == import::ID));
    for id in [COMPLETE, ESSENTIALS] {
        let mut workspace = Workspaces::builtin().open(id).0;
        let tabs = workspace.shown.tabs.clone();
        let every = tabs
            .iter()
            .flat_map(Tab::tools)
            .chain(workspace.hidden_tab().tools());
        assert!(
            every
                .into_iter()
                .all(|t| lives(t) == Some(Lives::ToolsPanel)),
            "{id}"
        );
        let before = workspace.shown.clone();
        for tab in tabs.iter().map(|tab| tab.id.clone()) {
            let tool = import::ID;
            for change in [
                Move::Up {
                    tool,
                    tab: tab.clone(),
                },
                Move::Down {
                    tool,
                    tab: tab.clone(),
                },
                Move::Pin {
                    tool,
                    tab: tab.clone(),
                },
                Move::Unpin {
                    tool,
                    tab: tab.clone(),
                },
                Move::ToTab {
                    tool,
                    from: None,
                    to: tab.clone(),
                },
                Move::ToTab {
                    tool,
                    from: Some(tab.clone()),
                    to: tab.clone(),
                },
                Move::Hide { tool },
            ] {
                assert!(!workspace.apply(&change), "{id}: {change:?}");
                assert_eq!(workspace.shown, before, "{id}: {change:?}");
            }
        }
    }
    let (shown, _) = layout_of(
        "version = 1\n[[tabs]]\nid = \"photos\"\n[order]\nphotos = [\"import\", \"export\"]\n",
    );
    assert!(
        !shown
            .tabs
            .iter()
            .any(|tab| tab.tools().any(|t| t == import::ID))
    );
    assert!(!shown.hidden.contains(&import::ID));
}

mod arranging;
mod layout;
mod main_controls;
mod own;
mod share;

/// What the writer says of each operation asked comes back in the order asked, with the
/// ticket it was asked with, even where two operations are equal: done where the file was
/// made, with the reason where it could not be, the file as it was; with nowhere to keep
/// files, done at once.
#[test]
fn the_writer_says_how_each_operation_went() {
    let folder = Folder::new("workspace-operated");
    let mut files = Files::new(folder.0.clone());
    let layout = Layout::started("Street", "New tab", Panels::default());
    let add = Op::Add {
        id: "street".to_owned(),
        layout,
    };
    let (ticket_a, ticket_b) = (Ticket::next(), Ticket::next());
    files.operate(ticket_a, &add);
    files.operate(ticket_b, &add);
    files.wait();
    let [(first, op, made), (second, _, again)] = &files.operated()[..] else {
        panic!("two answers");
    };
    assert_eq!((first, second, op), (&ticket_a, &ticket_b, &add));
    assert_eq!(made, &Ok(()));
    assert!(again.is_err(), "{again:?}");
    assert!(files.operated().is_empty());
    let file = folder.0.join("street.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    // A failed removal leaves the file.
    let delete = Op::Delete {
        id: "street".to_owned(),
    };
    files::fail_next_write(&file);
    files.operate(Ticket::next(), &delete);
    files.wait();
    let [(_, _, removed)] = &files.operated()[..] else {
        panic!("one answer");
    };
    assert!(removed.is_err(), "{removed:?}");
    assert_eq!(std::fs::read_to_string(&file).unwrap(), text);
    let ticket = Ticket::next();
    files.operate(ticket, &delete);
    files.wait();
    assert_eq!(files.operated(), [(ticket, delete.clone(), Ok(()))]);
    assert!(!file.exists());
    let mut nowhere = Files::nowhere();
    nowhere.operate(ticket, &delete);
    assert_eq!(nowhere.operated(), [(ticket, delete, Ok(()))]);
}
