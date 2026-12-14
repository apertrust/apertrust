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

//! The Settings dialog's toolbar (`docs/gui.md`, The Settings dialog): its page tabs'
//! sizes, driven by the pointer and the keys and read through AccessKit.

use apertrust_ui::components::settings::{LEAST, PageTab, PageTabs, WRAP};
use apertrust_ui::testing::harness;
use apertrust_ui::{Icon, Locale, Theme, fonts, install, set_locale, tr};
use egui::accesskit::Role;
use egui::{FontFamily, FontId, Id, Key, Modifiers, Rect, vec2};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};

const PAGES: [&str; 4] = ["General", "Import", "Processing", "Shortcuts"];

/// What the strip shows and what the person chose, as the dialog would keep it.
struct State {
    names: Vec<String>,
    /// Which cannot be chosen yet, by index.
    later: Vec<usize>,
    /// Which are dimmed, by index.
    dimmed: Vec<usize>,
    page: usize,
    width: f32,
    /// The room kept free of tabs at the strip's end.
    end: f32,
}

/// The toolbar over `names`, a button after it, in `width` points, in the language the
/// names are in (`locale`), the pages in `later` unable to be chosen and `dimmed` dimmed.
fn toolbar(
    names: &[&str],
    later: &[usize],
    dimmed: &[usize],
    width: f32,
) -> Harness<'static, State> {
    let state = State {
        names: names.iter().map(|name| (*name).to_owned()).collect(),
        later: later.to_vec(),
        dimmed: dimmed.to_vec(),
        page: 0,
        width,
        end: 0.0,
    };
    draw(state, Locale::EnGb)
}

fn draw(state: State, locale: Locale) -> Harness<'static, State> {
    let mut harness = harness()
        .with_size(vec2(state.width, 200.0))
        .with_context_setup(move |ctx| {
            install(ctx, Theme::default());
            set_locale(ctx, locale);
        })
        .build_ui_state(
            |ui, state: &mut State| {
                let pages: Vec<PageTab<'_>> = (state.names.iter().enumerate())
                    .map(|(i, name)| PageTab {
                        id: Id::unique(("page", i)),
                        name,
                        icon: Icon::Settings,
                        enabled: !state.later.contains(&i),
                        dimmed: state.dimmed.contains(&i),
                    })
                    .collect();
                let tabs = PageTabs::new("Pages", &pages, state.page, "Later").keep_end(state.end);
                if let Some(chosen) = tabs.show(ui) {
                    state.page = chosen;
                }
                // Something after it, for Tab to reach.
                let _ = ui.button("After");
            },
            state,
        );
    harness.run();
    harness
}

/// The real page names in `locale`, and the toolbar they make, as wide as the dialog.
fn in_locale(locale: Locale) -> Harness<'static, State> {
    let probe = harness()
        .with_context_setup(move |ctx| {
            install(ctx, Theme::default());
            set_locale(ctx, locale);
        })
        .build_ui_state(|_, _: &mut ()| {}, ());
    let ctx = probe.ctx.clone();
    let names = [
        "general",
        "import",
        "photos",
        "editing",
        "processing",
        "storage",
    ]
    .into_iter()
    .chain(["shortcuts", "presets", "ai"])
    .map(|page| tr(&ctx, &format!("settings-page-{page}")))
    .collect();
    let state = State {
        names,
        later: vec![6, 7, 8],
        dimmed: Vec::new(),
        page: 0,
        width: 900.0,
        end: 0.0,
    };
    draw(state, locale)
}

fn selected(harness: &Harness<'_, State>, name: &str) -> bool {
    let node = harness.get_by_role_and_label(Role::Tab, name);
    node.accesskit_node()
        .toggled()
        .is_some_and(|on| on == egui::accesskit::Toggled::True)
        || node.accesskit_node().is_selected() == Some(true)
}

/// Whether `a` and `b` are the same width but for the pixel rounding of a layout.
fn near(a: f32, b: f32) -> bool {
    (a - b).abs() < 1.0
}

/// A tab's rectangle.
fn tab(harness: &Harness<'_, State>, name: &str) -> Rect {
    harness.get_by_role_and_label(Role::Tab, name).rect()
}

/// How wide `text` is on one line in the toolbar's face, the Medium small text.
fn one_line(harness: &Harness<'_, State>, text: &str) -> f32 {
    let size = Theme::default().text.small;
    let font = FontId::new(size, FontFamily::Name(fonts::MEDIUM.into()));
    let mut width = 0.0;
    harness.ctx.fonts_mut(|fonts| {
        let galley = fonts.layout_no_wrap(text.to_owned(), font, egui::Color32::WHITE);
        width = galley.size().x;
    });
    width
}

/// Every tab's height, which is the strip's.
fn heights(harness: &Harness<'_, State>) -> Vec<f32> {
    let names = harness.state().names.clone();
    names
        .iter()
        .map(|name| tab(harness, name).height())
        .collect()
}

#[test]
fn the_toolbar_is_a_tab_list_a_click_chooses_a_page_and_one_not_ready_cannot_be_chosen() {
    let mut harness = toolbar(&PAGES, &[3], &[2], 600.0);
    harness.get_by_role_and_label(Role::TabList, "Pages");
    assert_eq!(harness.query_all_by_role(Role::Tab).count(), PAGES.len());
    let in_list = harness.query_all_by_role(Role::Tab).all(|node| {
        let mut above = node.accesskit_node().parent();
        while let Some(node) = above {
            if node.label().as_deref() == Some("Pages") {
                return true;
            }
            above = node.parent();
        }
        false
    });
    assert!(in_list, "the tabs are the list's");
    assert!(selected(&harness, "General"));
    assert!(!selected(&harness, "Import"));
    harness.get_by_role_and_label(Role::Tab, "Import").click();
    harness.run();
    assert_eq!(harness.state().page, 1);
    assert!(selected(&harness, "Import"));
    // A page that holds nothing yet takes no click; a dimmed one is chosen as any other.
    harness
        .get_by_role_and_label(Role::Tab, "Shortcuts")
        .click();
    harness.run();
    assert_eq!(harness.state().page, 1);
    harness
        .get_by_role_and_label(Role::Tab, "Processing")
        .click();
    harness.run();
    assert_eq!(harness.state().page, 2);
}

/// A short name's tab is [`LEAST`] wide; a longer one is as wide as its name and its room
/// at each end; one wider than [`WRAP`] stays whole on a line of its own and widens its
/// tab. A name never shows as cut: its tab is wide enough for its whole line.
#[test]
fn a_tab_is_as_wide_as_its_name_at_least_the_least_and_a_long_word_widens_it() {
    let names = ["AI", "Processing", "Przechowywanie"];
    let harness = toolbar(&names, &[], &[], 600.0);
    assert_eq!(tab(&harness, "AI").width(), LEAST);
    let processing = one_line(&harness, "Processing");
    assert!(processing < WRAP, "a name that fits its line: {processing}");
    let width = tab(&harness, "Processing").width();
    assert!(near(width, processing + 20.0), "{width} for {processing}");
    let word = one_line(&harness, "Przechowywanie");
    assert!(word > WRAP, "a word wider than the wrap: {word}");
    let width = tab(&harness, "Przechowywanie").width();
    assert!(near(width, word + 20.0), "{width} for {word}");
    // One after another from the strip's start, 2 points apart.
    let (first, second) = (tab(&harness, "AI"), tab(&harness, "Processing"));
    assert_eq!(second.left() - first.right(), 2.0);
}

/// A name wider than [`WRAP`] with a space in it wraps at the space onto a second line,
/// which makes its tab no wider than [`WRAP`] and its room, and every tab as high as it.
#[test]
fn a_long_name_wraps_at_its_space_and_every_tab_takes_the_tallest_height() {
    let one = toolbar(&["General", "Processing"], &[], &[], 600.0);
    let two = toolbar(
        &["General", "Processing", "Keyboard shortcuts"],
        &[],
        &[],
        600.0,
    );
    let whole = one_line(&two, "Keyboard shortcuts");
    assert!(whole > WRAP, "{whole}");
    let wrapped = tab(&two, "Keyboard shortcuts");
    assert!(wrapped.width() <= WRAP + 20.0, "wrapped: {wrapped:?}");
    assert!(wrapped.width() < whole + 20.0);
    // Two lines are a line taller than one, for every tab alike.
    let (a, b) = (heights(&one), heights(&two));
    assert!(a.iter().all(|h| *h == a[0]), "{a:?}");
    assert!(b.iter().all(|h| *h == b[0]), "{b:?}");
    let line = Theme::default().text.small;
    assert!(b[0] > a[0] + line, "{} over {}", b[0], a[0]);
}

/// The real names in Polish: "Skróty klawiszowe" wraps onto two lines, and "Przechowywanie"
/// widens its tab; in English no name wraps, so the toolbar is a line lower.
#[test]
fn polish_names_wrap_and_widen_as_english_ones_do_not() {
    let pl = in_locale(Locale::Pl);
    let en = in_locale(Locale::EnGb);
    let shortcuts = tab(&pl, "Skróty klawiszowe");
    assert!(shortcuts.width() <= WRAP + 20.0, "{shortcuts:?}");
    assert!(one_line(&pl, "Skróty klawiszowe") > WRAP);
    let storage = tab(&pl, "Przechowywanie");
    assert!(storage.width() > WRAP + 20.0, "{storage:?}");
    let word = one_line(&pl, "Przechowywanie");
    assert!(near(storage.width(), word + 20.0), "{storage:?} for {word}");
    let (pl_high, en_high) = (heights(&pl), heights(&en));
    assert!(pl_high.iter().all(|h| *h == pl_high[0]), "{pl_high:?}");
    assert!(en_high.iter().all(|h| *h == en_high[0]), "{en_high:?}");
    assert!(pl_high[0] > en_high[0] + Theme::default().text.small);
    // The English short names are all the least or a little more.
    for name in ["General", "Import", "AI"] {
        assert!(tab(&en, name).width() >= LEAST);
    }
}

/// Every shipped language's toolbar fits the dialog's 900 points beside Find a setting's 180
/// and their gap, so the tabs never reach it. The pseudo-locale's longer words do.
#[test]
fn every_language_s_toolbar_fits_the_dialog_s_width() {
    for locale in Locale::ALL.into_iter().filter(|l| *l != Locale::Pseudo) {
        let harness = in_locale(locale);
        let names = harness.state().names.clone();
        let first = tab(&harness, &names[0]);
        let last = tab(&harness, names.last().expect("a page"));
        let s = Theme::default().spacing;
        let find = 180.0 + s.l - s.m + s.s;
        let room = 900.0 - 2.0 * s.m - find;
        assert!(
            last.right() - first.left() <= room,
            "{locale:?}: {} over {room}",
            last.right() - first.left()
        );
    }
}

/// The toolbar is one Tab stop: Tab reaches the chosen tab, and the next Tab leaves the
/// strip for what follows it, whichever tab is chosen.
#[test]
fn the_toolbar_is_one_tab_stop_the_chosen_tab() {
    for chosen in [0, 2] {
        let mut harness = toolbar(&PAGES, &[3], &[], 600.0);
        harness.state_mut().page = chosen;
        harness.run();
        harness.key_press(Key::Tab);
        harness.run();
        let name = PAGES[chosen];
        assert!(harness.get_by_role_and_label(Role::Tab, name).is_focused());
        harness.key_press(Key::Tab);
        harness.run();
        assert!(harness.get_by_label("After").is_focused(), "page {chosen}");
        // And back, from what follows it, to the chosen tab.
        harness.key_press_modifiers(Modifiers::SHIFT, Key::Tab);
        harness.run();
        assert!(harness.get_by_role_and_label(Role::Tab, name).is_focused());
    }
}

/// ← and → choose the next tab that can be chosen, → and ← stopping at the ends, Home and
/// End the first and the last, the focus going with the choice.
#[test]
fn the_arrows_home_and_end_choose_a_tab_that_can_be_chosen_and_stop_at_the_ends() {
    let mut harness = toolbar(&PAGES, &[3], &[], 600.0);
    harness.key_press(Key::Tab);
    harness.run();
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().page, 1);
    assert!(
        harness
            .get_by_role_and_label(Role::Tab, "Import")
            .is_focused()
    );
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().page, 2);
    // Shortcuts cannot be chosen, so → stops at Processing.
    harness.key_press(Key::ArrowRight);
    harness.run();
    assert_eq!(harness.state().page, 2);
    harness.key_press(Key::ArrowLeft);
    harness.run();
    assert_eq!(harness.state().page, 1);
    harness.key_press(Key::Home);
    harness.run();
    assert_eq!(harness.state().page, 0);
    harness.key_press(Key::ArrowLeft);
    harness.run();
    assert_eq!(harness.state().page, 0);
    // End is the last that can be chosen, not Shortcuts.
    harness.key_press(Key::End);
    harness.run();
    assert_eq!(harness.state().page, 2);
    assert!(
        harness
            .get_by_role_and_label(Role::Tab, "Processing")
            .is_focused()
    );
}

/// The tabs are centred in the strip; where they would reach the room kept at its end, as
/// the Settings dialog keeps for Find a setting, they move toward the start just enough to
/// clear it, and never past the start.
#[test]
fn the_tabs_are_centred_and_clear_the_room_kept_at_the_end() {
    let row = |harness: &Harness<'_, State>| {
        let tabs = harness.query_all_by_role(Role::Tab).map(|tab| tab.rect());
        tabs.reduce(|a, b| a.union(b)).expect("the tabs")
    };
    let mut harness = toolbar(&PAGES, &[], &[], 600.0);
    let strip = harness.get_by_role(Role::TabList).rect();
    let tabs = row(&harness);
    assert!(
        near(tabs.center().x, strip.center().x),
        "{tabs:?} {strip:?}"
    );
    // A little room at the end leaves them centred.
    harness.state_mut().end = 20.0;
    harness.run();
    assert_eq!(row(&harness), tabs);
    // More than centred tabs leave: they end where it starts.
    harness.state_mut().end = 200.0;
    harness.run();
    let moved = row(&harness);
    assert!(
        near(moved.right(), strip.right() - 200.0),
        "{moved:?} {strip:?}"
    );
    assert!(near(moved.width(), tabs.width()));
    // More than the strip has: they start at its start.
    harness.state_mut().end = 500.0;
    harness.run();
    assert!(near(row(&harness).left(), strip.left()), "{strip:?}");
}
