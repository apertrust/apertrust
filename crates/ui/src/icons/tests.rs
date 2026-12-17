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

use std::collections::BTreeSet;

use super::*;

#[test]
fn every_file_follows_the_icon_rules() {
    for icon in Icon::ALL {
        let name = icon.name();
        let source = icon.source();
        let tree = usvg::Tree::from_str(
            source,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )
        .unwrap_or_else(|e| panic!("{name}.svg: {e}"));
        // Lucide's 24-unit box, but for the app icon's, the caret's and Windows' caption
        // buttons', which are their size.
        let side = if icon.keeps_its_box() {
            icon.size()
        } else {
            24.0
        };
        let size = tree.size();
        assert_eq!(
            (size.width(), size.height()),
            (side, side),
            "{name}.svg's box is not {side} units"
        );
        // Lucide's weight, set once on the <svg>, where `render` replaces it: a 2-unit
        // stroke, round caps and joins.
        if !icon.keeps_its_box() {
            let start = source.find("<svg").unwrap();
            let root = &source[start..start + source[start..].find('>').unwrap()];
            for attribute in [
                r#"stroke-width="2""#,
                r#"stroke-linecap="round""#,
                r#"stroke-linejoin="round""#,
            ] {
                assert!(root.contains(attribute), "{name}.svg lacks {attribute}");
            }
            assert_eq!(
                source.matches("stroke-width").count(),
                1,
                "{name}.svg sets a stroke width other than its <svg>'s"
            );
        }
        // One colour: no colour but currentColor is named. Only a filled form, and the
        // app icon's cut, may cut shapes out, with the one mask their rules allow.
        let filled = Icon::ALL.iter().any(|&i| i != icon && i.filled() == icon);
        let masked = filled || icon == Icon::AppIcon;
        let source = if masked {
            source.replace("url(#cut)", "")
        } else {
            source.to_owned()
        };
        if source.contains("<mask") {
            assert!(masked, "{name}.svg uses a mask but is not a filled form");
            assert_eq!(source.matches("<mask").count(), 1, "{name}.svg");
            assert!(source.contains(r#"<mask id="cut""#), "{name}.svg");
        }
        for forbidden in ["#", "rgb(", "<text", "<image", "Gradient", "<filter"] {
            assert!(!source.contains(forbidden), "{name}.svg uses {forbidden}");
        }
    }
}

#[test]
fn every_icon_renders_at_any_size() {
    for icon in Icon::ALL {
        for pixels in [10, 14, 28, 44] {
            let image =
                render(icon, pixels, pixels as f32).unwrap_or_else(|| panic!("{}", icon.name()));
            assert_eq!(image.resolution(), [pixels as usize; 2]);
            let inked = image.pixels().iter().filter(|p| p.a() > 0).count();
            assert!(inked > 0, "{} draws nothing at {pixels}px", icon.name());
            // White, so a tint gives the theme's colour exactly.
            assert!(
                image
                    .pixels()
                    .iter()
                    .all(|p| p.r() == p.a() && p.g() == p.a() && p.b() == p.a()),
                "{} is not white",
                icon.name()
            );
        }
    }
}

/// The app's icon is its rounded square filled, with the Slider A, its marker among it,
/// cut out of it, as the macOS app icon places the A.
#[test]
fn the_app_icon_is_its_square_with_the_a_cut_out() {
    let image = render(Icon::AppIcon, 256, 20.0).unwrap();
    let alpha = |x: usize, y: usize| image.pixels()[y * 256 + x].a();
    // The rounded corner, the A's left leg and its marker are cut; the square beside
    // the A is ink.
    assert_eq!(alpha(2, 2), 0);
    assert_eq!(alpha(113, 93), 0);
    assert_eq!(alpha(126, 156), 0);
    assert_eq!(alpha(40, 128), 255);
    assert_eq!(alpha(128, 240), 255);
}

#[test]
fn a_filled_form_matches_its_outline() {
    for icon in Icon::ALL {
        let filled = icon.filled();
        if filled != icon {
            assert_eq!(filled.size(), icon.size(), "{}", icon.name());
            assert_eq!(filled.name(), format!("{}-filled", icon.name()));
            assert_eq!(filled.filled(), filled, "{}", filled.name());
        }
    }
}

#[test]
fn a_picture_keeps_its_colours_and_its_proportions() {
    // Two squares side by side, red and blue, in a box offset as the logo's is.
    let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="20" height="10" viewBox="5 5 20 10"><rect x="5" y="5" width="10" height="10" fill="#FF0000"/><rect x="15" y="5" width="10" height="10" fill="#0000FF"/></svg>"##;
    let ctx = egui::Context::default();
    let texture = Picture::new("test", source).texture(&ctx, 40).unwrap();
    assert_eq!(texture.resolution(), [40, 20]);
    let tree = usvg::Tree::from_str(
        source,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .unwrap();
    let image = rasterise(&tree, 40, 20).unwrap();
    assert_eq!(image.pixels()[40 * 10 + 5], Color32::from_rgb(255, 0, 0));
    assert_eq!(image.pixels()[40 * 10 + 35], Color32::from_rgb(0, 0, 255));
}

/// The ink down a column of `image`, in pixels of full coverage.
fn ink_down(image: &ColorImage, x: usize) -> f32 {
    let [w, h] = image.resolution();
    (0..h)
        .map(|y| image.pixels()[y * w + x].a() as f32 / 255.0)
        .sum()
}

/// The section header's end inset counts on ⋯'s last dot ending 4 of Lucide's 24 units
/// inside its box, less half the line drawn round it (`Section`'s buttons): 1.7 points
/// at 14. Changing the icon fails here before it moves the header's ink off the rows'
/// edge.
#[test]
fn the_options_ink_ends_four_units_inside_its_box() {
    let (points, ppp) = (14.0, 16.0);
    let pixels = (points * ppp) as u32;
    let image = render(Icon::Options, pixels, points).unwrap();
    let [w, h] = image.resolution();
    let last = (0..w)
        .rev()
        .find(|&x| (0..h).any(|y| image.pixels()[y * w + x].a() > 127))
        .unwrap();
    let inside = (w - 1 - last) as f32 / ppp;
    let expected = 4.0 / 24.0 * points - STROKE / 2.0;
    assert!(
        (inside - expected).abs() < 0.1,
        "{inside} points inside, {expected} expected"
    );
}

#[test]
fn lines_are_as_wide_at_every_size() {
    // The menu's three level lines, crossed by a column through their middle.
    for (pixels, ppp) in [
        (10, 1.0),
        (14, 1.0),
        (16, 1.0),
        (22, 1.0),
        (28, 2.0),
        (44, 2.0),
    ] {
        let points = pixels as f32 / ppp;
        let image = render(Icon::Menu, pixels, points).unwrap();
        let width = ink_down(&image, pixels as usize / 2) / 3.0 / ppp;
        assert!(
            (width - STROKE).abs() < 0.1,
            "{width} points wide at {pixels} pixels, {ppp} a point"
        );
    }
}

#[test]
fn the_heavy_stroke_is_a_quarter_heavier() {
    // The menu's three level lines, at twice the size, as a chosen cursor is drawn.
    let image = render_stroked(Icon::Menu, 32, 16.0, STROKE_HEAVY).unwrap();
    let width = ink_down(&image, 16) / 3.0 / 2.0;
    assert!((width - STROKE_HEAVY).abs() < 0.1, "{width} points wide");
}

#[test]
fn the_magnifiers_hold_their_lens_at_the_top_right() {
    for icon in [Icon::ZoomIn, Icon::ZoomOut] {
        let image = render(icon, 48, 48.0).unwrap();
        let [left, right] = [6, 42].map(|x| ink_down(&image, x));
        // Down the left edge the handle, down the right the lens, which is taller.
        assert!(right > left, "{}: {left} left, {right} right", icon.name());
        let handle = |x: usize, y: usize| image.pixels()[y * 48 + x].a();
        assert!(handle(6, 42) > 0 && handle(42, 42) == 0, "{}", icon.name());
    }
}

#[test]
fn every_icon_derived_from_lucide_names_its_source_and_licence() {
    let licence = include_str!("../../assets/icons/LICENSE-Lucide");
    assert!(licence.starts_with("ISC License"));
    assert!(licence.contains("Copyright (c) 2026 Lucide Icons and Contributors"));
    assert!(licence.contains("The MIT License (MIT)"));
    assert!(licence.contains("Copyright (c) 2013-present Cole Bemis"));
    // The icons Lucide's licence lists as derived from Feather, under the MIT licence.
    let feather: Vec<&str> = licence
        .split("derived from the Feather project:")
        .nth(1)
        .and_then(|rest| rest.trim().lines().next())
        .unwrap()
        .split(", ")
        .collect();
    for icon in Icon::ALL {
        let first = icon.source().lines().next().unwrap();
        match icon.lucide() {
            Some(lucide) => {
                let licence = if feather.contains(&lucide) {
                    "itself derived from Feather, MIT licence"
                } else {
                    "ISC licence"
                };
                let notice = format!(
                    r#"<!-- Derived from Lucide's "{lucide}" (https://lucide.dev), {licence}"#
                );
                assert!(first.starts_with(&notice), "{}.svg: {first}", icon.name());
            }
            None => assert!(!icon.source().contains("Lucide"), "{}", icon.name()),
        }
    }
}

/// The icons Lucide's licence lists as derived from Feather, under the MIT licence.
fn from_feather() -> Vec<&'static str> {
    include_str!("../../assets/icons/LICENSE-Lucide")
        .split("derived from the Feather project:")
        .nth(1)
        .and_then(|rest| rest.trim().lines().next())
        .unwrap()
        .split(", ")
        .collect()
}

/// A list as the credits write one, `a, b and c`, its words split apart.
fn listed(text: &str) -> BTreeSet<String> {
    text.trim_end_matches('.')
        .replace(" and ", ", ")
        .split(", ")
        .map(str::to_owned)
        .collect()
}

/// The icons' README names each icon once with its source, as `Icon::file` maps it:
/// drawn for Apertrust, or the Lucide icon its file says, from Feather where it is.
#[test]
fn the_icons_readme_names_each_icon_s_source_as_its_file_does() {
    let readme = include_str!("../../assets/icons/README.md");
    let feather = from_feather();
    let quoted = |text: &str| -> Vec<String> {
        text.split('`')
            .skip(1)
            .step_by(2)
            .map(str::to_owned)
            .collect()
    };
    let mut named = Vec::new();
    for row in readme.lines().filter(|l| l.starts_with("| `")) {
        let cells: Vec<&str> = row.split('|').map(str::trim).collect();
        let (icons, source) = (cells[1], cells[2]);
        let mut names = quoted(icons);
        if icons.contains("their filled forms") {
            let filled: Vec<String> = names.iter().map(|n| format!("{n}-filled")).collect();
            names.extend(filled);
        }
        let sources = quoted(source);
        for (i, name) in names.iter().enumerate() {
            let icon = Icon::ALL
                .into_iter()
                .find(|icon| icon.name() == name)
                .unwrap_or_else(|| panic!("README names no icon {name}"));
            if source.starts_with("Drawn for Apertrust") {
                assert_eq!(icon.lucide(), None, "{name}");
                continue;
            }
            let lucide = if sources.len() == 1 {
                &sources[0]
            } else {
                &sources[i % sources.len()]
            };
            assert_eq!(icon.lucide(), Some(lucide.as_str()), "{name}");
            let mit = feather.contains(&lucide.as_str());
            assert_eq!(source.contains("from Feather"), mit, "{name}");
        }
        named.extend(names);
    }
    named.sort();
    let mut all: Vec<String> = Icon::ALL.iter().map(|i| i.name().to_owned()).collect();
    all.sort();
    assert_eq!(named, all, "each icon once");
}

/// CREDITS.md, which About shows, lists every Lucide icon Apertrust's are derived from
/// under its licence, and every icon drawn for Apertrust.
#[test]
fn the_credits_list_the_icons_as_their_files_name_their_sources() {
    let credits = include_str!("../../../../CREDITS.md");
    let line = |start: &str| {
        let line = credits
            .lines()
            .find(|l| l.starts_with(start))
            .unwrap_or_else(|| panic!("CREDITS.md has no line {start}"));
        line[start.len()..]
            .trim_start_matches("Lucide's ")
            .to_owned()
    };
    let feather = from_feather();
    let lucide: BTreeSet<&str> = Icon::ALL.iter().filter_map(|i| i.lucide()).collect();
    let (mit, isc): (BTreeSet<&str>, BTreeSet<&str>) =
        lucide.into_iter().partition(|name| feather.contains(name));
    let owned = |set: BTreeSet<&str>| set.into_iter().map(str::to_owned).collect();
    assert_eq!(
        listed(&line("- Derived from Lucide, under the ISC licence: ")),
        owned(isc)
    );
    assert_eq!(
        listed(&line(
            "- Derived from Lucide's icons from Feather, under the MIT licence: "
        )),
        owned(mit)
    );
    let drawn = line("- Drawn for Apertrust: ");
    let (plain, filled) = drawn
        .split_once(", with the filled forms of ")
        .unwrap_or((drawn.as_str(), ""));
    let mut listed_drawn = listed(plain);
    if !filled.is_empty() {
        listed_drawn.extend(listed(filled).into_iter().map(|n| format!("{n}-filled")));
    }
    let ours: BTreeSet<String> = Icon::ALL
        .iter()
        .filter(|i| i.lucide().is_none())
        .map(|i| i.name().to_owned())
        .collect();
    assert_eq!(listed_drawn, ours);
}

#[test]
fn names_are_unique() {
    let mut names: Vec<_> = Icon::ALL.iter().map(|i| i.name()).collect();
    names.sort_unstable();
    names.dedup();
    assert_eq!(names.len(), Icon::ALL.len());
}

/// The app converts each image to the display's profile as it is uploaded (decision 26), so
/// an icon or a picture kept from before a new transform is made again.
#[test]
fn icons_and_pictures_are_made_again_for_a_new_display_transform() {
    let ctx = egui::Context::default();
    let source = r##"<svg xmlns="http://www.w3.org/2000/svg" width="10" height="10"><rect width="10" height="10" fill="#FF0000"/></svg>"##;
    let picture = Picture::new("test", source);
    let icon = || texture(&ctx, Icon::ALL[0], 16, 16.0, STROKE).unwrap().id();
    let (icon_made, picture_made) = (icon(), picture.texture(&ctx, 10).unwrap().id());
    assert_eq!(icon(), icon_made);
    assert_eq!(picture.texture(&ctx, 10).unwrap().id(), picture_made);
    crate::set_display_generation(&ctx, 1);
    assert_ne!(icon(), icon_made);
    assert_ne!(picture.texture(&ctx, 10).unwrap().id(), picture_made);
}

#[test]
fn the_icons_for_tabs_are_the_last_of_all_palette_to_globe() {
    assert_eq!(Icon::FOR_TABS.len(), 33);
    assert_eq!(Icon::FOR_TABS.first(), Some(&Icon::Palette));
    assert_eq!(Icon::FOR_TABS.last(), Some(&Icon::Globe));
}
