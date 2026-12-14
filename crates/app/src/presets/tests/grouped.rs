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

//! A tool's presets grouped under headings by their names (`presets::groups`): the
//! pull-down's order and what each line is, and the drawn pull-down's heading, the names
//! it reads and the preset a click on a grouped one applies.

use super::*;

/// A line of the pull-down for the preset named `name`, checked or not.
fn line(item: Item, name: &str, checked: bool) -> Line {
    Line {
        item,
        name: name.to_owned(),
        checked: Ok(checked),
    }
}

/// A built-in line, named as its file is.
fn built(id: &str, name: &str) -> Line {
    line(Item::Builtin(id.to_owned()), name, false)
}

/// The person's line.
fn own(name: &str, checked: bool) -> Line {
    line(Item::Apply(name.to_owned()), name, checked)
}

/// Each entry of `entries` as a test reads it: a line as `-`, a group's title as `# title`,
/// an item as its words, its indent in spaces first and ✓ after it where checked.
fn shape(entries: &[MenuEntry]) -> Vec<String> {
    (entries.iter())
        .map(|entry| match entry {
            MenuEntry::Separator => "-".to_owned(),
            MenuEntry::Group(title) => format!("# {title}"),
            MenuEntry::Item(item) => {
                let tick = if item.checked == Some(true) {
                    " ✓"
                } else {
                    ""
                };
                format!("{}{}{tick}", " ".repeat(item.indent.into()), item.text)
            }
            other => panic!("an entry no pull-down holds: {other:?}"),
        })
        .collect()
}

/// The built-in presets in no group come first, then each group in order, then the person's
/// the same way, the ✓ on the matching one wherever it is, the commands last.
#[test]
fn the_pull_down_lists_no_group_first_then_each_group_built_in_then_own() {
    let words = Translator::new(Locale::EnGb);
    let menu = Menu {
        folder: PathBuf::new(),
        chosen: Some("Portraits | Warm".to_owned()),
        alerts: true,
    };
    let builtins = vec![
        built("a", "Family | Soft"),
        built("b", "Plain built-in"),
        built("c", "Family | Strong"),
        built("d", "Other | One"),
    ];
    let own = vec![
        own("Portraits | Cool", false),
        own("Mine", false),
        own("Portraits | Warm", true),
        own("Family | Soft", false),
    ];
    let entries = pull_down(false, [builtins, own], &menu, &words);
    assert_eq!(
        shape(&entries),
        [
            "Default settings",
            "-",
            "Plain built-in",
            "# Family",
            " Soft",
            " Strong",
            "# Other",
            " One",
            "-",
            "Mine",
            "# Portraits",
            " Cool",
            " Warm ✓",
            "# Family",
            " Soft",
            "-",
            "Save as Preset…",
            "Rename…",
            "Delete…",
        ]
        // Update shows only where the chosen preset no longer matches.
        .map(|line| line.to_owned())
        .to_vec()
    );
    // A grouped preset keeps its whole name for its item, so choosing it finds its file.
    let warm = entries.iter().find_map(|entry| match entry {
        MenuEntry::Item(item) if item.text == "Warm" => Some(item.id.clone()),
        _ => None,
    });
    assert_eq!(warm.as_deref(), Some("preset-apply:Portraits | Warm"));
    assert_eq!(
        Item::of("preset-apply:Portraits | Warm"),
        Some(Item::Apply("Portraits | Warm".to_owned()))
    );
}

/// Update, Rename… and Delete… act on the grouped preset chosen last, named whole.
#[test]
fn update_names_a_grouped_preset_whole() {
    let words = Translator::new(Locale::EnGb);
    let menu = Menu {
        folder: PathBuf::new(),
        chosen: Some("Portraits | Warm".to_owned()),
        alerts: true,
    };
    let entries = pull_down(
        false,
        [Vec::new(), vec![own("Portraits | Warm", false)]],
        &menu,
        &words,
    );
    let texts: Vec<String> = (entries.iter())
        .filter_map(|entry| match entry {
            MenuEntry::Item(item) => Some(item.text.clone()),
            _ => None,
        })
        .collect();
    assert!(
        texts.contains(&"Update “Portraits | Warm”".to_owned()),
        "{texts:?}"
    );
}

/// The person's presets saved in `folder` for the grouped pull-down: two in Portraits, one
/// in none.
fn portraits(folder: &Path) {
    saved(folder, "Portraits | Warm", &exposed(1.2));
    saved(folder, "Portraits | Cool", &exposed(-0.5));
    saved(folder, "Night street", &exposed(0.3));
}

/// A group's heading is read as a heading, never a menu item, with its own name under it
/// read with it; the preset whose values the tool holds is checked, in its group.
#[test]
fn the_drawn_pull_down_shows_a_heading_and_reads_each_preset_with_its_group() {
    let folder = scratch("grouped-drawn");
    portraits(&folder);
    let mut harness = panel(Builtin::Dark, &folder, exposed(1.2));
    opened(&mut harness);
    harness.get_by_role_and_label(Role::Heading, "Portraits");
    assert!(
        harness
            .query_by_role_and_label(Role::MenuItem, "Portraits")
            .is_none()
    );
    let warm = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Portraits, Warm");
    assert_eq!(warm.accesskit_node().toggled(), Some(Toggled::True));
    let cool = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Portraits, Cool");
    assert_eq!(cool.accesskit_node().toggled(), Some(Toggled::False));
    // Its own name alone is drawn, and said with the group only where it is in one.
    assert!(harness.query_by_label("Warm").is_none());
    let plain = harness.get_by_role_and_label(Role::MenuItemCheckBox, "Night street");
    assert_eq!(plain.accesskit_node().toggled(), Some(Toggled::False));
    let _ = fs::remove_dir_all(&folder);
}

/// A click on a heading changes nothing and leaves the pull-down open; the arrow keys pass
/// over it, from the preset in no group to the first of its group.
#[test]
fn a_heading_takes_no_click_and_no_focus() {
    let folder = scratch("grouped-heading");
    portraits(&folder);
    let mut harness = panel(Builtin::Dark, &folder, exposed(1.2));
    opened(&mut harness);
    harness
        .get_by_role_and_label(Role::Heading, "Portraits")
        .click();
    harness.run();
    assert!(harness.state().changes.is_empty());
    harness.get_by_role_and_label(Role::MenuItemCheckBox, "Portraits, Warm");
    assert!(
        !harness
            .get_by_role_and_label(Role::Heading, "Portraits")
            .accesskit_node()
            .is_focused()
    );
    // The keys start on Default settings and pass over the heading, each step on an item.
    let mut focused = Vec::new();
    for _ in 0..3 {
        harness.key_press(egui::Key::ArrowDown);
        harness.run();
        let now = harness.get_all_by_role(Role::MenuItemCheckBox);
        let now = now.filter(|node| node.accesskit_node().is_focused());
        focused.push(
            now.filter_map(|node| node.accesskit_node().label())
                .collect::<Vec<_>>(),
        );
    }
    assert_eq!(
        focused,
        [
            ["Magic Lantern defaults"],
            ["Night street"],
            ["Portraits, Cool"]
        ]
    );
    let heading = harness.get_by_role_and_label(Role::Heading, "Portraits");
    assert!(!heading.accesskit_node().is_focused());
    let _ = fs::remove_dir_all(&folder);
}

/// A click on a preset under a heading applies the preset by its whole name.
#[test]
fn a_grouped_preset_is_applied_by_its_click_under_its_whole_name() {
    let folder = scratch("grouped-click");
    portraits(&folder);
    let mut harness = panel(Builtin::Dark, &folder, exposed(1.2));
    opened(&mut harness);
    harness
        .get_by_role_and_label(Role::MenuItemCheckBox, "Portraits, Cool")
        .click();
    harness.run();
    assert_eq!(
        harness.state().changes,
        [Change::Preset {
            tool: "exposure",
            item: Item::Apply("Portraits | Cool".to_owned())
        }]
    );
    let _ = fs::remove_dir_all(&folder);
}

fn photograph_grouped(which: Builtin, name: &str) {
    let folder = scratch(name);
    portraits(&folder);
    let mut harness = panel(which, &folder, exposed(1.2));
    harness.set_size(egui::vec2(400.0, 420.0));
    opened(&mut harness);
    harness.snapshot(name);
    let _ = fs::remove_dir_all(&folder);
}

#[test]
fn grouped_presets_in_the_dark_theme() {
    photograph_grouped(Builtin::Dark, "presets-grouped-dark");
}

#[test]
fn grouped_presets_in_the_light_theme() {
    photograph_grouped(Builtin::Light, "presets-grouped-light");
}
