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

/// A theme file that still names the Toolbar's and the Tools panel's sizes as before
/// (decision 95) reads to the same sizes, whole or over a built-in theme.
#[test]
fn a_theme_file_with_the_old_size_names_reads_as_one_with_the_new() {
    let now = Builtin::Dark.source();
    let before = now
        .replace("\ntoolbar = ", "\ntop_bar = ")
        .replace("\ntools_panel = ", "\nside_panel = ");
    assert_ne!(before, now);
    assert_eq!(
        Theme::from_toml(&before).unwrap(),
        Theme::from_toml(now).unwrap()
    );
    let over = |names: (&str, &str)| {
        let text = format!(
            "extends = 'dark'\n[sizes]\n{} = 50.0\n{} = 400.0\n",
            names.0, names.1
        );
        Theme::from_toml(&text).unwrap().sizes
    };
    let sizes = over(("top_bar", "side_panel"));
    assert_eq!((sizes.toolbar, sizes.tools_panel), (50.0, 400.0));
    assert_eq!(sizes, over(("toolbar", "tools_panel")));
    // Both names in one file: serde refuses the second as a duplicate field.
    let both = now.replace("\ntoolbar = 44.0", "\ntoolbar = 44.0\ntop_bar = 50.0");
    let error = Theme::from_toml(&both).unwrap_err().to_string();
    assert!(error.contains("duplicate field `toolbar`"), "{error}");
}

#[test]
fn high_contrast_overrides_keep_the_body_text_promise() {
    let theme = Theme::from_toml(
        "extends = 'high-contrast'\n[colors]\ntext = '#888888'\npanel = '#000000'",
    )
    .unwrap();
    assert!(theme.check().iter().any(|issue| matches!(issue, Issue::Contrast { token: "text", against: "panel", minimum, .. } if *minimum == TEXT_AAA)));
}

#[test]
fn transparent_text_is_checked_as_displayed() {
    let mut theme = Theme::builtin(Builtin::Light);
    theme.colors.text = Color32::from_rgba_unmultiplied(0, 0, 0, 1);
    theme.colors.panel = Color32::WHITE;
    assert!(theme.check().iter().any(|issue| matches!(
        issue,
        Issue::Contrast {
            token: "text",
            against: "panel",
            ..
        }
    )));
}

#[test]
fn every_built_in_theme_is_an_option() {
    let options: Vec<Builtin> = Builtin::OPTIONS.iter().map(|(b, _)| *b).collect();
    assert_eq!(options, Builtin::ALL);
}

#[test]
fn the_built_in_themes_parse_and_pass_their_checks() {
    for which in Builtin::ALL {
        let theme = Theme::builtin(which);
        assert_eq!(theme.check(), vec![], "{}", which.id());
    }
}

/// The border of a text input under the pointer is a neutral grey 3:1 against both its wells
/// in every built-in theme, and a theme that loses that is told which token fell short.
#[test]
fn the_input_hover_border_is_neutral_and_reads_on_both_wells() {
    for which in Builtin::ALL {
        let c = Theme::builtin(which).colors;
        let [r, g, b, a] = c.input_hover_border.to_srgba_unmultiplied();
        assert!(r == g && g == b && a == 255, "{}", which.id());
        for well in [c.sunken, c.sunken_hover] {
            let ratio = contrast(c.input_hover_border, well);
            assert!(ratio >= CONTROL, "{}: {ratio}", which.id());
        }
    }
    let mut theme = Theme::builtin(Builtin::Dark);
    theme.colors.input_hover_border = theme.colors.sunken_hover;
    assert!(theme.check().iter().any(|issue| matches!(
        issue,
        Issue::Contrast {
            token: "input_hover_border",
            against: "sunken_hover",
            ..
        }
    )));
    theme.colors.input_hover_border = theme.colors.accent;
    assert!(theme.check().contains(&Issue::NotNeutral {
        token: "input_hover_border"
    }));
}

/// A settings slider's track is a step darker than `sunken`, where `sunken` is not
/// black already, and opaque.
#[test]
fn the_deep_well_is_a_step_darker_than_sunken() {
    for which in Builtin::ALL {
        let c = Theme::builtin(which).colors;
        let deep = c.sunken_deep();
        assert_eq!(deep.a(), 255, "{}", which.id());
        if c.sunken == Color32::BLACK {
            assert_eq!(deep, Color32::BLACK);
        } else {
            assert!(luminance(deep) < luminance(c.sunken), "{}", which.id());
        }
    }
}

#[test]
fn the_scroll_bar_s_thumb_is_quiet_and_brightens_in_steps() {
    for which in Builtin::ALL {
        let c = Theme::builtin(which).colors;
        let [rest, hover, active] = [c.scroll_thumb, c.scroll_thumb_hover, c.scroll_thumb_active]
            .map(|thumb| contrast(thumb, c.sunken));
        let name = which.id();
        // Seen at rest, but never bright where the theme is not high contrast.
        assert!(rest >= 2.4, "{name}: {rest:.2}");
        if which != Builtin::HighContrast {
            assert!(rest <= 2.7, "{name}: {rest:.2}");
        }
        // Each state a clear step up from the last.
        assert!(hover >= rest * 1.25, "{name}: {rest:.2} then {hover:.2}");
        assert!(
            active >= hover * 1.25,
            "{name}: {hover:.2} then {active:.2}"
        );
    }
}

#[test]
fn a_plate_lifts_under_the_pointer_and_dips_when_pressed() {
    // How far a plate's tone stands from the panel it is drawn on.
    let apart = |c: &Colors, plate: Color32| contrast(plate, c.panel);
    for which in [Builtin::Dark, Builtin::Grey, Builtin::Light] {
        let c = Theme::builtin(which).colors;
        let [rest, hover, pressed] =
            [c.button, c.button_hover, c.button_pressed].map(|plate| apart(&c, plate));
        assert!(hover > rest && rest > pressed, "{which:?}");
        assert!(pressed > 1.0, "{which:?}: a pressed plate still shows");
        // A step apart from every ground, with no edge.
        for ground in [c.sunken, c.panel, c.raised] {
            assert_ne!(c.button, ground, "{which:?}");
        }
        assert_eq!(c.button_edge.a(), 0, "{which:?}");
    }
    // In high contrast every ground is black, and the edge carries the plate.
    let c = Theme::builtin(Builtin::HighContrast).colors;
    assert_eq!(c.button_edge.a(), 255);
    assert!(contrast(c.button_edge, c.panel) >= TEXT_AAA);
    // A disabled plate's edge, text_disabled, is held to a control's part there too.
    assert!((contrast(c.text_disabled, c.panel) - 6.25).abs() < 0.01);
    let dim = Theme::from_toml(
        r##"
            extends = "high-contrast"
            [colors]
            text_disabled = "#404040"
            "##,
    )
    .unwrap();
    assert!(dim.check().iter().any(|issue| matches!(
        issue,
        Issue::Contrast {
            token: "text_disabled",
            against: "panel",
            minimum: CONTROL,
            ..
        }
    )));
    // A theme that draws an edge too faint to see is named, its disabled edge readable
    // there.
    let faint = Theme::from_toml(
        r##"
            extends = "dark"
            [colors]
            button_edge = "#3A3A3A"
            text_disabled = "#9A9A9A"
            "##,
    )
    .unwrap();
    assert!(matches!(
        faint.check().as_slice(),
        [
            Issue::Contrast {
                token: "button_edge",
                against: "panel",
                ..
            },
            Issue::Contrast {
                token: "button_edge",
                against: "raised",
                ..
            }
        ]
    ));
}

#[test]
fn egui_s_own_widgets_take_the_plate_edged_only_when_pressed() {
    for which in Builtin::ALL {
        let theme = Theme::builtin(which);
        let ctx = egui::Context::default();
        set_theme(&ctx, theme.clone());
        let c = &theme.colors;
        let w = ctx.global_style().visuals.widgets.clone();
        for (state, fill, edge, words) in [
            (w.inactive, c.button, Color32::TRANSPARENT, c.text),
            (
                w.hovered,
                c.button_hover,
                Color32::TRANSPARENT,
                c.text_on_button_hover,
            ),
            (w.active, c.button_pressed, c.button_edge, c.text),
        ] {
            assert_eq!(state.fg_stroke.color, words, "{which:?}");
            assert_eq!(state.bg_fill, fill, "{which:?}");
            assert_eq!(state.weak_bg_fill, fill, "{which:?}");
            assert_eq!(state.bg_stroke.color, edge, "{which:?}");
        }
    }
}

#[test]
fn dark_is_the_default() {
    assert_eq!(Theme::default(), Theme::builtin(Builtin::Dark));
    assert!(Theme::default().dark);
}

#[test]
fn high_contrast_meets_aaa_for_text() {
    let t = Theme::builtin(Builtin::HighContrast);
    let c = &t.colors;
    for (fg, bg) in [
        (c.text, c.panel),
        (c.text_secondary, c.panel),
        (c.accent_text, c.panel),
        (c.text_on_accent, c.accent),
    ] {
        assert!(contrast(fg, bg) >= 7.0, "{fg:?} on {bg:?}");
    }
}

#[test]
fn a_user_theme_overrides_single_tokens() {
    let theme = Theme::from_toml(
        r##"
            extends = "dark"
            name = "Mine"
            [colors]
            accent_text = "#FFB000"
            [text]
            body = 14.0
            "##,
    )
    .unwrap();
    let dark = Theme::builtin(Builtin::Dark);
    assert_eq!(theme.name, "Mine");
    assert_eq!(
        theme.colors.accent_text,
        Color32::from_rgb(0xFF, 0xB0, 0x00)
    );
    assert_eq!(theme.text.body, 14.0);
    assert_eq!(theme.colors.panel, dark.colors.panel);
    assert_eq!(theme.sizes, dark.sizes);
}

#[test]
fn a_failing_theme_still_loads_and_names_the_token() {
    let theme = Theme::from_toml(
        r##"
            extends = "light"
            [colors]
            text_secondary = "#C8C8C8"
            photo_surround = "#808090"
            "##,
    )
    .unwrap();
    let issues = theme.check();
    assert!(issues.iter().any(|i| matches!(
        i,
        Issue::Contrast {
            token: "text_secondary",
            against: "panel",
            ..
        }
    )));
    assert!(issues.contains(&Issue::NotNeutral {
        token: "photo_surround"
    }));
    assert!(issues.iter().all(|i| !i.to_string().is_empty()));
}

#[test]
fn the_caption_reads_on_every_background_and_a_choice_replaces_the_surround() {
    for which in Builtin::ALL {
        let theme = Theme::builtin(which);
        for background in Background::ALL {
            let colors = theme.clone().with_background(Some(background)).colors;
            let ratio = contrast(colors.text_on_surround(), background.grey());
            assert!(ratio >= TEXT, "{which:?} on {background:?}: {ratio}");
            // The stars' and Reject's outlines and the labels' rings too.
            let ratio = contrast(colors.surround_text_secondary, background.grey());
            assert!(
                ratio >= CONTROL,
                "{which:?}'s marks on {background:?}: {ratio}"
            );
        }
        // Each built-in theme's own surround is one of the six, which changes nothing.
        let own = Background::of(theme.colors.photo_surround);
        assert!(own.is_some());
        assert_eq!(theme.clone().with_background(own), theme);
        assert_eq!(theme.clone().with_background(None), theme);
    }
    let dark = Theme::builtin(Builtin::Dark).colors;
    assert_eq!(dark.text_on_surround(), dark.surround_text);
    let medium = Theme::builtin(Builtin::Dark).with_background(Some(Background::Medium));
    assert_eq!(
        medium.colors.text_on_surround(),
        dark.surround_text_on_light
    );
    // The dark theme's #A0A0A0 reads 1.7:1 on Medium, so its marks take the caption's text.
    assert_eq!(
        medium.colors.surround_text_secondary,
        dark.surround_text_on_light
    );
}

#[test]
fn a_menu_s_chosen_line_shows_and_stands_out_in_high_contrast() {
    let same = Theme::from_toml(
        r##"
            extends = "dark"
            [colors]
            menu_hover = "#363636"
            "##,
    )
    .unwrap();
    let unseen = Issue::Unseen {
        token: "menu_hover",
        against: "raised",
    };
    assert_eq!(same.check(), vec![unseen.clone()]);
    assert_eq!(
        unseen.to_string(),
        "menu_hover is the same colour as raised, so it cannot be seen"
    );
    // A dark band with light text, as the dark theme's, apart from raised but far under
    // 3:1, would be too faint in high contrast.
    let faint = Theme::from_toml(
        r##"
            extends = "high-contrast"
            [colors]
            menu_hover = "#333333"
            text_on_menu_hover = "#FFFFFF"
            "##,
    )
    .unwrap();
    assert!(matches!(
        faint.check().as_slice(),
        [Issue::Contrast {
            token: "menu_hover",
            against: "raised",
            minimum: CONTROL,
            ..
        }]
    ));
    let dark = Theme::builtin(Builtin::Dark).colors;
    assert!(contrast(dark.menu_hover, dark.raised) < CONTROL);
    // Its text is held to AAA there, which AA's 4.5:1 does not meet; text failing both
    // is named once, against the stricter.
    for grey in ["#666666", "#BBBBBB"] {
        let grey_text = Theme::from_toml(&format!(
            "extends = \"high-contrast\"\n[colors]\ntext_on_menu_hover = \"{grey}\"\n"
        ))
        .unwrap();
        assert!(
            matches!(
                grey_text.check().as_slice(),
                [Issue::Contrast {
                    token: "text_on_menu_hover",
                    against: "menu_hover",
                    minimum: TEXT_AAA,
                    ..
                }]
            ),
            "{grey}"
        );
    }
    // A disabled line on the band stays readable there.
    let light_disabled = Theme::from_toml(
        r##"
            extends = "high-contrast"
            [colors]
            text_disabled = "#B0B0B0"
            "##,
    )
    .unwrap();
    assert!(matches!(
        light_disabled.check().as_slice(),
        [Issue::Contrast {
            token: "text_disabled",
            against: "menu_hover",
            minimum: CONTROL,
            ..
        }]
    ));
    // A band the very colour of raised is named once, as unseen, in high contrast too.
    let unseen_there = Theme::from_toml(
        r##"
            extends = "high-contrast"
            [colors]
            menu_hover = "#0A0A0A"
            text_on_menu_hover = "#FFFFFF"
            text_disabled = "#8C8C8C"
            "##,
    )
    .unwrap();
    assert_eq!(unseen_there.check(), vec![unseen.clone()]);
    // The rules follow the theme a file extends, whatever it is named.
    let renamed = Theme::from_toml(
        r##"
            extends = "high-contrast"
            name = "Mine"
            [colors]
            menu_hover = "#333333"
            text_on_menu_hover = "#FFFFFF"
            "##,
    )
    .unwrap();
    assert_eq!(renamed.check(), faint.check());
    // The dark, grey and light themes draw the chosen line's text as before, in
    // text_strong.
    for which in [Builtin::Dark, Builtin::Grey, Builtin::Light] {
        let c = Theme::builtin(which).colors;
        assert_eq!(c.text_on_menu_hover, c.text_strong, "{which:?}");
    }
}

#[test]
fn a_slider_row_too_short_for_its_parts_is_named_with_them() {
    // 18 + 16 + 2 points of parts in a row of 35.
    let theme = Theme::from_toml(
        r##"
            extends = "dark"
            [spacing]
            xxs = 2.0
            [sizes]
            field = 18.0
            track_strip = 16.0
            slider_row = 35.0
            "##,
    )
    .unwrap();
    let issue = Issue::TooSmall {
        token: "sizes.slider_row",
        size: 35.0,
        parts: "sizes.field (sizes.target where larger) + sizes.track_strip + spacing.xxs",
        minimum: 36.0,
    };
    assert_eq!(theme.check(), vec![issue.clone()]);
    assert_eq!(
        issue.to_string(),
        "sizes.slider_row is 35 points, less than sizes.field (sizes.target where larger) + \
         sizes.track_strip + spacing.xxs (36 points), which it holds"
    );
    // Exactly the parts' height is enough, with no padding above; the built-in themes
    // leave 3 points there.
    let mut exact = theme;
    exact.sizes.slider_row = 36.0;
    assert_eq!(exact.check(), vec![]);
    let dark = Theme::builtin(Builtin::Dark);
    let s = &dark.sizes;
    assert_eq!(
        s.slider_row - (s.field + s.track_strip + dark.spacing.xxs),
        3.0
    );
}

#[test]
fn bad_files_are_refused_with_a_reason() {
    assert!(matches!(
        Theme::from_toml("extends = \"sepia\""),
        Err(ThemeError::UnknownBase(b)) if b == "sepia"
    ));
    assert!(matches!(
        Theme::from_toml("extends = \"dark\"\n[colors]\ntext = \"white\""),
        Err(ThemeError::Toml(_))
    ));
    assert!(matches!(
        Theme::from_toml("extends = \"dark\"\n[colors]\nglow = \"#FFFFFF\""),
        Err(ThemeError::Toml(_))
    ));
    // A full theme has to name every token.
    assert!(matches!(
        Theme::from_toml("name = \"Half\"\ndark = true"),
        Err(ThemeError::Toml(_))
    ));
}

#[test]
fn contrast_matches_wcag() {
    assert!((contrast(Color32::WHITE, Color32::BLACK) - 21.0).abs() < 0.01);
    assert!((contrast(Color32::WHITE, Color32::WHITE) - 1.0).abs() < 1e-6);
    // #767676 on white is the classic 4.54:1.
    let grey = Color32::from_rgb(0x76, 0x76, 0x76);
    assert!((contrast(grey, Color32::WHITE) - 4.54).abs() < 0.01);
}

#[test]
fn hex_colours() {
    assert_eq!(
        hex::parse("#1D1D1B"),
        Some(Color32::from_rgb(0x1D, 0x1D, 0x1B))
    );
    assert_eq!(
        hex::parse("#FF3B3080"),
        Some(Color32::from_rgba_unmultiplied(0xFF, 0x3B, 0x30, 0x80))
    );
    assert_eq!(hex::parse("1D1D1B"), None);
    assert_eq!(hex::parse("#1D1D1"), None);
    assert_eq!(hex::parse("#GGGGGG"), None);
}

/// An opaque colour reads as `#RRGGBB` in either case and is written upper case; any other
/// text, an alpha or a sign among them, reads as none.
#[test]
fn opaque_colours_read_and_write_as_rrggbb() {
    let blue = Color32::from_rgb(0x2F, 0x80, 0xED);
    assert_eq!(read_rgb("#2F80ED"), Some(blue));
    assert_eq!(read_rgb("#2f80ed"), Some(blue));
    assert_eq!(write_rgb(blue), "#2F80ED");
    assert_eq!(read_rgb(&write_rgb(Color32::BLACK)), Some(Color32::BLACK));
    for text in [
        "2F80ED",
        "#2F80E",
        "#2F80ED80",
        "#GGGGGG",
        "#+F80ED",
        "teal",
        "",
    ] {
        assert_eq!(read_rgb(text), None, "{text}");
    }
}

#[test]
fn setting_a_theme_makes_it_current() {
    let ctx = egui::Context::default();
    assert_eq!(*theme(&ctx), Theme::default());
    let light = Theme::builtin(Builtin::Light);
    set_theme(&ctx, light.clone());
    assert_eq!(*theme(&ctx), light);
    assert_eq!(ctx.global_style().visuals.panel_fill, light.colors.panel);
    assert!(!ctx.global_style().visuals.dark_mode);
}

#[test]
fn menus_popups_and_tooltips_use_the_themed_edge_and_shadow() {
    for which in Builtin::ALL {
        let theme = Theme::builtin(which);
        let ctx = egui::Context::default();
        set_theme(&ctx, theme.clone());
        let visuals = &ctx.global_style().visuals;
        assert_eq!(visuals.window_fill, theme.colors.raised);
        assert_eq!(
            visuals.window_stroke,
            Stroke::new(theme.shape.popup_hairline, theme.colors.menu_edge)
        );
        assert_eq!(
            visuals.window_corner_radius,
            radius(theme.shape.popup_radius)
        );
        assert_eq!(visuals.menu_corner_radius, radius(theme.shape.popup_radius));
        let shadow = egui::Shadow {
            offset: theme.elevation.shadow_offset,
            blur: theme.elevation.shadow_blur,
            spread: theme.elevation.shadow_spread,
            color: theme.colors.menu_shadow,
        };
        assert_eq!(visuals.window_shadow, shadow);
        assert_eq!(visuals.popup_shadow, shadow);
    }
}

#[test]
fn a_radius_token_becomes_whole_egui_corners() {
    for (token, corners) in [
        (6.0, 6),
        (8.0, 8),
        (5.4, 5),
        (5.5, 6),
        (0.0, 0),
        (-1.0, 0),
        (300.0, 255),
    ] {
        assert_eq!(radius(token), CornerRadius::same(corners), "{token}");
    }
}

/// Touch mode's sizes (decision 94, `docs/gui.md`, Touch mode's sizes) over every built-in
/// theme: the frame's as its table says, every one a target at least 44 points, and the
/// rest of the theme as it is. Standard leaves the theme alone.
#[test]
fn touch_mode_has_the_frame_s_sizes_of_its_table() {
    for which in Builtin::ALL {
        let standard = Theme::builtin(which);
        assert_eq!(standard.in_mode(Mode::Standard), standard);
        let touch = standard.in_mode(Mode::Touch);
        let s = &touch.sizes;
        assert_eq!(
            (s.toolbar, s.toolbar_labelled, s.toolbar_item),
            (64.0, 64.0, 56.0)
        );
        assert_eq!(
            (s.cursor_well, s.cursor_face, s.cursor_face_height),
            (52.0, 44.0, 44.0)
        );
        assert_eq!((s.bar, s.bar_button), (48.0, 44.0));
        assert_eq!((s.caption_button, s.menu_line), (44.0, 44.0));
        assert_eq!((s.cursor_chevron, s.toolbar_done), (44.0, 44.0));
        for (name, target) in [
            ("toolbar_item", s.toolbar_item),
            ("toolbar_button", s.toolbar_button),
            ("bar_button", s.bar_button),
            ("caption_button", s.caption_button),
            ("cursor_face", s.cursor_face),
            ("cursor_face_alone", s.cursor_face_alone),
            ("cursor_face_height", s.cursor_face_height),
            ("cursor_chevron", s.cursor_chevron),
            ("toolbar_done", s.toolbar_done),
            ("menu_line", s.menu_line),
        ] {
            assert!(target >= 44.0, "{which:?}: {name} is {target}");
        }
        // A text field's row, and every other token, stay the theme's.
        assert_eq!(s.row, standard.sizes.row, "{which:?}");
        assert_eq!(
            Theme {
                sizes: standard.sizes.clone(),
                ..touch
            },
            standard
        );
    }
}

/// A graph's point, line and bars in every built-in theme: the point 9 across, the line 1.5
/// and the bars a slider's track; in Touch mode the point 14, grown as the marker's circle
/// grows, its line and bars the theme's.
#[test]
fn every_theme_has_a_graph_s_point_line_and_bars_and_touch_a_larger_point() {
    for which in Builtin::ALL {
        let standard = Theme::builtin(which);
        let s = &standard.sizes;
        assert_eq!(
            (s.curve_point, s.curve_line, s.curve_bar),
            (9.0, 1.5, standard.shape.track),
            "{which:?}"
        );
        let touch = standard.in_mode(Mode::Touch);
        let s = &touch.sizes;
        assert_eq!(
            (s.curve_point, s.curve_line, s.curve_bar),
            (14.0, 1.5, touch.shape.track),
            "{which:?}"
        );
    }
}

/// Touch mode's sizes for the Tools panel (decision 94, `docs/gui.md`, Touch mode's sizes)
/// over every built-in theme: as its table says, 360 points wide at first and at least
/// where Standard's are 320 and 240, its targets at least 44 points, and a
/// slider row tall enough for its top line a target high. Standard's have no least target.
#[test]
fn touch_mode_has_the_tools_panel_s_sizes_of_its_table() {
    for which in Builtin::ALL {
        let standard = Theme::builtin(which);
        assert_eq!(standard.sizes.target, 0.0, "{which:?}");
        let s = &standard.sizes;
        assert_eq!((s.tools_panel, s.tools_panel_least), (320.0, 240.0));
        let touch = standard.in_mode(Mode::Touch);
        let s = &touch.sizes;
        assert_eq!((s.tools_panel, s.tools_panel_least), (360.0, 360.0));
        assert_eq!((s.section_header, s.section_slot), (48.0, 44.0));
        assert_eq!((s.slider_row, s.panel_line), (64.0, 48.0));
        assert_eq!((s.switch_width, s.switch_height), (40.0, 24.0));
        assert_eq!(s.target, 44.0);
        for (name, side) in [
            ("field", s.field),
            ("control", s.control),
            ("section_button", s.section_button),
        ] {
            let target = s.target_of(side);
            assert!(target >= 44.0, "{which:?}: {name}'s target is {target}");
        }
        assert_eq!(touch.check(), vec![], "{which:?}");
    }
}

/// The theme components read follows the mode: Touch's sizes once Touch mode is set, the
/// chosen theme's again once Standard is, whichever of the two was set first.
#[test]
fn the_theme_in_use_follows_the_mode() {
    let ctx = egui::Context::default();
    set_theme(&ctx, Theme::builtin(Builtin::Light));
    crate::set_mode(&ctx, Mode::Touch);
    assert_eq!(theme(&ctx).sizes.toolbar, 64.0);
    assert_eq!(theme(&ctx).name, "light");
    crate::set_mode(&ctx, Mode::Standard);
    assert_eq!(*theme(&ctx), Theme::builtin(Builtin::Light));
    crate::set_mode(&ctx, Mode::Touch);
    set_theme(&ctx, Theme::builtin(Builtin::Grey));
    assert_eq!(
        *theme(&ctx),
        Theme::builtin(Builtin::Grey).in_mode(Mode::Touch)
    );
    // The theme chosen stays Standard's, so a context copying it looks the same in its
    // own mode.
    assert_eq!(*chosen_theme(&ctx), Theme::builtin(Builtin::Grey));
    let copy = egui::Context::default();
    set_theme(&copy, (*chosen_theme(&ctx)).clone());
    assert_eq!(theme(&copy).sizes.menu_line, 26.0);
}

/// Touch mode's sizes and Android's Font size apply together, whichever is set first, the
/// heights then holding the type, and neither reaches the theme chosen, which a context
/// copies as given.
#[test]
fn the_mode_and_the_font_size_apply_together() {
    let doubled = || FontSizes::new(FontSizes::asked().into_iter().map(|sp| (sp, sp * 2.0)));
    let grey = Theme::builtin(Builtin::Grey);
    let both = || {
        (grey.in_mode(Mode::Touch))
            .following(&doubled())
            .holding_its_type()
    };
    let ctx = egui::Context::default();
    set_theme(&ctx, grey.clone());
    crate::set_mode(&ctx, Mode::Touch);
    set_font_sizes(&ctx, Some(doubled()));
    assert_eq!(*theme(&ctx), both());
    assert_eq!(theme(&ctx).sizes.toolbar, 64.0);
    assert_eq!(theme(&ctx).text.body, grey.text.body * 2.0);
    let other = egui::Context::default();
    set_font_sizes(&other, Some(doubled()));
    set_theme(&other, grey.clone());
    crate::set_mode(&other, Mode::Touch);
    assert_eq!(*theme(&other), both());
    assert_eq!(*chosen_theme(&ctx), grey);
    crate::set_mode(&ctx, Mode::Standard);
    assert_eq!(
        *theme(&ctx),
        grey.clone().following(&doubled()).holding_its_type()
    );
    set_font_sizes(&ctx, None);
    assert_eq!(*theme(&ctx), grey);
}

/// Every line of a mark's words reaches 4.5:1 on its plate over the brightest and the
/// darkest photo, in every theme, and 7:1 in the high-contrast theme, as all its text does.
#[test]
fn a_mark_s_words_read_on_their_plate_over_any_photo() {
    for which in Builtin::ALL {
        let c = Theme::builtin(which).colors;
        let least = match which {
            Builtin::HighContrast => 7.0,
            _ => 4.5,
        };
        let plate = c.overlay_plate;
        let alpha = f32::from(plate.a()) / 255.0;
        for photo in [Color32::WHITE, Color32::BLACK] {
            // The plate's channels are premultiplied, its alpha already in them.
            let over = |plate: u8, photo: u8| {
                (f32::from(plate) + f32::from(photo) * (1.0 - alpha)).round() as u8
            };
            let under = Color32::from_rgb(
                over(plate.r(), photo.r()),
                over(plate.g(), photo.g()),
                over(plate.b(), photo.b()),
            );
            for text in [c.overlay_text, c.overlay_text_secondary] {
                let ratio = contrast(text, under);
                assert!(ratio >= least, "{which:?} {text:?} over {photo:?}: {ratio}");
            }
        }
    }
}

/// The focus ring is held to a control's part on the Settings header too, where the frame
/// strip's close button draws it with no fill on Windows and Linux.
#[test]
fn a_focus_ring_lost_on_the_settings_header_is_named() {
    let lost = Theme::from_toml(
        r##"
            extends = "dark"
            [colors]
            dialog_header = "#D07A3C"
            "##,
    )
    .unwrap();
    assert!(lost.check().iter().any(|issue| matches!(
        issue,
        Issue::Contrast {
            token: "focus_ring",
            against: "dialog_header",
            minimum: CONTROL,
            ..
        }
    )));
}
