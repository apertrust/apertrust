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

use eframe::egui;

use super::*;

#[test]
fn f6_cycles_through_the_regions_that_have_something_to_focus() {
    let rect = |y: f32| egui::Rect::from_min_size(egui::pos2(0.0, y), egui::vec2(100.0, 10.0));
    let regions = [rect(0.0), rect(10.0), rect(20.0), rect(30.0)];
    let widget = |n: u64, y: f32| {
        (
            egui::Id::unique(n),
            egui::Rect::from_min_size(egui::pos2(5.0, y + 2.0), egui::vec2(5.0, 5.0)),
        )
    };
    // Nothing to focus in the viewer bar (region 1).
    let widgets = [
        widget(1, 0.0),
        widget(2, 0.0),
        widget(3, 20.0),
        widget(4, 30.0),
    ];
    let id = egui::Id::unique;
    assert_eq!(next_region(&regions, &widgets, None, true), Some(id(1)));
    assert_eq!(next_region(&regions, &widgets, None, false), Some(id(4)));
    assert_eq!(
        next_region(&regions, &widgets, Some(id(2)), true),
        Some(id(3))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(3)), true),
        Some(id(4))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(4)), true),
        Some(id(1))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(3)), false),
        Some(id(1))
    );
    assert_eq!(
        next_region(&regions, &widgets, Some(id(1)), false),
        Some(id(4))
    );
    assert_eq!(next_region(&regions, &[], None, true), None);
}

#[test]
fn tab_goes_region_by_region_skipping_one_with_nothing_to_focus() {
    let rect = |y: f32| egui::Rect::from_min_size(egui::pos2(0.0, y), egui::vec2(100.0, 10.0));
    let regions = [rect(0.0), rect(10.0), rect(20.0), rect(30.0)];
    let widget = |n: u64, y: f32| {
        (
            egui::Id::unique(n),
            egui::Rect::from_min_size(egui::pos2(5.0, y + 2.0), egui::vec2(5.0, 5.0)),
        )
    };
    // Met out of the regions' order, as egui meets its side panels before the panel
    // drawn last: the Toolbar's second last. Nothing in region 1; the fifth outside every
    // region, met after the fourth, the Browser's.
    let widgets = [
        widget(1, 0.0),
        widget(3, 20.0),
        widget(4, 30.0),
        widget(5, 50.0),
        widget(2, 0.0),
    ];
    let id = egui::Id::unique;
    let tab =
        |focused: Option<u64>, forward| next_widget(&regions, &widgets, focused.map(id), forward);
    assert_eq!(tab(None, true), Some(id(1)));
    assert_eq!(tab(None, false), Some(id(5)));
    assert_eq!(tab(Some(1), true), Some(id(2)));
    assert_eq!(tab(Some(2), true), Some(id(3)));
    assert_eq!(tab(Some(3), true), Some(id(4)));
    assert_eq!(tab(Some(4), true), Some(id(5)));
    assert_eq!(tab(Some(5), true), Some(id(1)));
    assert_eq!(tab(Some(1), false), Some(id(5)));
    assert_eq!(tab(Some(3), false), Some(id(2)));
    // Shift+F6 from the fifth goes back from the Browser, as from the fourth.
    let f6 = next_region(&regions, &widgets, Some(id(5)), false);
    assert_eq!(f6, Some(id(3)));
    assert_eq!(next_widget(&regions, &[], None, true), None);
}

/// A widget scrolled wholly out of its list has a part in sight that egui makes inverted,
/// its clip's edge past its own, whose centre can lie in another region: a Tools panel
/// section scrolled up past the panel's tab bar, its centre over the Toolbar. It goes with
/// the widget before it, the panel's tab, not with the Toolbar's, so Tab from the
/// Toolbar's last control reaches the tab first.
#[test]
fn a_widget_scrolled_out_of_sight_stays_with_the_one_before_it() {
    let rect = |x0, y0, x1, y1| egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1));
    let (toolbar, panel) = (rect(0.0, 0.0, 1000.0, 40.0), rect(0.0, 40.0, 300.0, 800.0));
    // The panel's sections, clipped under its tab bar; one scrolled 160 points above it.
    let sections = rect(0.0, 100.0, 300.0, 800.0);
    let scrolled = sections.intersect(rect(10.0, -80.0, 290.0, -60.0));
    assert!(!scrolled.is_positive() && toolbar.contains(scrolled.center()));
    let id = egui::Id::unique;
    let widgets = [
        (id(1), rect(10.0, 10.0, 30.0, 30.0)),
        (id(2), rect(10.0, 50.0, 60.0, 80.0)),
        (id(3), scrolled),
        (id(4), rect(10.0, 120.0, 290.0, 140.0)),
    ];
    let regions = [toolbar, panel];
    let tab = |focused, forward| next_widget(&regions, &widgets, Some(id(focused)), forward);
    assert_eq!(tab(1, true), Some(id(2)));
    assert_eq!(tab(2, true), Some(id(3)));
    assert_eq!(tab(2, false), Some(id(1)));
}
