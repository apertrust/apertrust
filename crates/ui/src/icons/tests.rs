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
            // A picker cursor's mask sets a second, 6 units, its line and a gap as wide each side.
            let own = if icon.overhang() > 0.0 { 2 } else { 1 };
            assert_eq!(
                source.matches("stroke-width").count(),
                own,
                "{name}.svg sets a stroke width other than its <svg>'s"
            );
            if icon.overhang() > 0.0 {
                assert!(source.contains(r#"stroke-width="6""#), "{name}.svg");
            }
        }
        // One colour: no colour but currentColor is named. Only a filled form, and the
        // app icon's cut, may cut shapes out, with the one mask their rules allow.
        let filled = Icon::ALL.iter().any(|&i| i != icon && i.filled() == icon);
        let reaches = icon.overhang() > 0.0;
        let masked = filled || icon == Icon::AppIcon || reaches;
        let source = if masked {
            source.replace("url(#cut)", "")
        } else {
            source.to_owned()
        };
        // A picker cursor's mask names its black and white as hex, the colours of a mask.
        let source = if reaches {
            source.replace("#fff", "").replace("#000", "")
        } else {
            source
        };
        if source.contains("<mask") {
            assert!(
                masked,
                "{name}.svg uses a mask but is neither a filled form nor reaches past its box"
            );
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
            let side = pixels as usize + (pixels as f32 * icon.overhang() / 24.0).ceil() as usize;
            assert_eq!(image.resolution(), [side; 2]);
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

const PICKER_CURSORS: [Icon; 10] = [
    Icon::PickArea,
    Icon::PickWhiteBalance,
    Icon::PickExposure,
    Icon::PickExposureReference,
    Icon::PickColourCalibration,
    Icon::PickColourBalanceGlobal,
    Icon::PickColourBalanceShadows,
    Icon::PickColourBalanceMidTones,
    Icon::PickColourBalanceHighlights,
    Icon::PickToneEqualizer,
];

/// Every `pick-*` file of the icons folder is a picker cursor, in [`PICKER_CURSORS`], whose
/// tests then draw it, but the plain pipette's filled form, which is no cursor of its own.
#[test]
fn every_picker_cursor_icon_file_is_among_the_picker_cursors() {
    let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("assets/icons");
    let known: BTreeSet<&str> = PICKER_CURSORS.iter().map(|icon| icon.name()).collect();
    let mut files = Vec::new();
    for entry in std::fs::read_dir(&folder).expect("the icons folder") {
        let name = entry.expect("an entry").file_name();
        let name = name.to_string_lossy();
        if let Some(stem) = name.strip_suffix(".svg")
            && stem.starts_with("pick-")
            && stem != Icon::PickFilled.name()
        {
            files.push(stem.to_owned());
        }
    }
    assert!(
        files.len() >= known.len(),
        "the folder was not read: {files:?}"
    );
    for stem in &files {
        assert!(
            known.contains(stem.as_str()),
            "{stem}.svg is no entry of PICKER_CURSORS, so the outline tests skip it"
        );
    }
}

/// A picker cursor's pipette is the plain pipette's, where it is and at what size, whatever
/// the size and the line, and its mark is drawn past the box, not clipped at it.
#[test]
fn a_picker_cursor_keeps_the_pipette_where_it_is_and_draws_its_overhang() {
    for (pixels, points, stroke) in [
        (12, 12.0, STROKE),
        (16, 16.0, STROKE),
        (32, 16.0, STROKE),
        (28, 14.0, STROKE_HEAVY),
        (44, 22.0, STROKE),
    ] {
        let plain = render_stroked(Icon::Pick, pixels, points, stroke).unwrap();
        let [side, _] = plain.resolution();
        let mut reaches_the_end = false;
        for icon in PICKER_CURSORS {
            let image = render_stroked(icon, pixels, points, stroke).unwrap();
            let [w, h] = image.resolution();
            assert_eq!(w, h);
            assert!(w > side, "{} has no room for its overhang", icon.name());
            // The mark and its gap start 10 units in or more: the pipette left of 9 units, its
            // tip and body, is the plain one.
            let clear = (9.0 / 24.0 * side as f32) as usize;
            for y in 0..side {
                for x in 0..clear {
                    assert_eq!(
                        image.pixels()[y * w + x],
                        plain.pixels()[y * side + x],
                        "{} at {x}, {y}, {pixels} pixels",
                        icon.name()
                    );
                }
            }
            // Ink past the box's end edge is the overhang, drawn by every mark but the
            // thermometer, which stays inside; none below the box: no mark is lower than the
            // pipette's tip.
            let past = |x: usize, y: usize| image.pixels()[y * w + x].a() > 0;
            reaches_the_end |= (side..w).any(|x| (0..side).any(|y| past(x, y)));
            assert!(
                (side..w).all(|y| (0..w).all(|x| !past(x, y))),
                "{} below the box",
                icon.name()
            );
            // No cap is cut off at the texture's edge: drawn into a canvas larger still, at
            // the same scale, nothing falls outside the texture.
            let tree = stroked_tree(icon, "#FFFFFF", stroke * 24.0 / points).unwrap();
            let big = w as u32 + 8;
            let pixmap = render_pixmap_at(&tree, big, big, pixels as f32 / 24.0).unwrap();
            let outside = (0..big)
                .flat_map(|y| (0..big).map(move |x| (x, y)))
                .filter(|&(x, y)| x as usize >= w || y as usize >= w)
                .filter(|&(x, y)| pixmap.pixel(x, y).unwrap().alpha() > 0)
                .count();
            assert_eq!(
                outside,
                0,
                "{} is cut at the texture's edge at {pixels} pixels, {stroke}",
                icon.name()
            );
            // Nothing but white and clear: the mask cut, never a grey colour of its own.
            assert!(
                image
                    .pixels()
                    .iter()
                    .all(|p| p.r() == p.a() && p.g() == p.a()),
                "{}",
                icon.name()
            );
        }
        assert!(
            reaches_the_end,
            "no mark is drawn past the end edge at {pixels} pixels"
        );
    }
}

/// The mask's gap is cut out of the pipette of each picker icon at any line: where its mark
/// comes near it, the pipette has less ink than the plain one has, at the heavy line as at
/// the light.
#[test]
fn a_picker_icons_gap_is_cut_out_of_the_pipette() {
    for stroke in [STROKE, STROKE_HEAVY] {
        let pixels = 192;
        let plain = render_stroked(Icon::Pick, pixels, 16.0, stroke).unwrap();
        let box_side = pixels as usize;
        for icon in PICKER_CURSORS {
            let marked = render_stroked(icon, pixels, 16.0, stroke).unwrap();
            let [w, _] = marked.resolution();
            let cut = (0..box_side * box_side)
                .filter(|i| {
                    let (x, y) = (i % box_side, i / box_side);
                    plain.pixels()[y * box_side + x].a()
                        > marked.pixels()[y * w + x].a().saturating_add(64)
                })
                .count();
            assert!(cut > 0, "{} cuts no gap at {stroke}", icon.name());
        }
    }
}

/// The gap is as wide as the line at any line: each picker icon's mask strokes its mark 3
/// times the line's width, the line and a gap of one line each side.
#[test]
fn a_picker_icons_gap_follows_the_line() {
    fn mask_strokes(group: &usvg::Group, widths: &mut Vec<f32>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => {
                    if let Some(mask) = inner.mask() {
                        collect_strokes(mask.root(), widths);
                    }
                    mask_strokes(inner, widths);
                }
                usvg::Node::Path(_) | usvg::Node::Image(_) | usvg::Node::Text(_) => {}
            }
        }
    }
    fn collect_strokes(group: &usvg::Group, widths: &mut Vec<f32>) {
        for node in group.children() {
            match node {
                usvg::Node::Group(inner) => collect_strokes(inner, widths),
                usvg::Node::Path(path) => widths.extend(path.stroke().map(|s| s.width().get())),
                usvg::Node::Image(_) | usvg::Node::Text(_) => {}
            }
        }
    }
    for icon in PICKER_CURSORS {
        for units in [1.5_f32, 2.0, 2.75] {
            let tree = stroked_tree(icon, "#000", units).unwrap();
            let mut widths = Vec::new();
            mask_strokes(tree.root(), &mut widths);
            assert!(
                !widths.is_empty() && widths.iter().all(|w| (w - units * 3.0).abs() < 1e-3),
                "{}'s mask strokes {widths:?} at a {units}-unit line",
                icon.name()
            );
        }
    }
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

/// A pointer's badge keeps its outline, three times its line, whole in its square at every
/// pointer size, a picker's mark past its box included, drawn as large as that allows, and
/// its line lands on its outline: both passes at one place and scale.
#[test]
fn a_badge_s_outline_stays_in_its_square() {
    for side in [24_u32, 32, 48, 64] {
        let pixels = side.div_ceil(2);
        let line = (side as f32 / 24.0).max(1.0);
        let halo = 3.0 * line;
        for icon in std::iter::once(Icon::Pick).chain(PICKER_CURSORS) {
            let (tree, at) = badge_tree(icon, pixels, halo, halo, "#000000").unwrap();
            let (_, over) = badge_tree(icon, pixels, line, halo, "#FFFFFF").unwrap();
            assert_eq!(at, over, "{icon:?} at {side}: the passes apart");
            // Drawn into a canvas `pixels` wider all round: the ink outside the square is
            // what the square would cut.
            let mut canvas = tiny_skia::Pixmap::new(3 * pixels, 3 * pixels).unwrap();
            let shift = pixels as f32;
            resvg::render(&tree, at.post_translate(shift, shift), &mut canvas.as_mut());
            let width = canvas.width();
            let inside = pixels..2 * pixels;
            let (mut cut, mut edge) = (0_u32, 0_u32);
            for (n, pixel) in canvas.pixels().iter().enumerate() {
                let (x, y) = (n as u32 % width, n as u32 / width);
                let alpha = u32::from(pixel.alpha());
                if inside.contains(&x) && inside.contains(&y) {
                    if [x, y].iter().any(|v| *v == pixels || *v == 2 * pixels - 1) {
                        edge = edge.max(alpha);
                    }
                } else {
                    cut = cut.max(alpha);
                }
            }
            // tiny-skia's antialiasing steps by a quarter pixel, so an outline that just fits
            // may cover a quarter of the pixel past it; before the fit the cut was whole.
            assert!(
                cut < 64,
                "{icon:?} at {side}: outline cut, alpha {cut} outside"
            );
            assert!(edge >= 128, "{icon:?} at {side}: drawn smaller than fits");
        }
    }
}
