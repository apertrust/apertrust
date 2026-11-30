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

//! The gallery: every token, icon and, as they arrive, every component, in every theme
//! (`docs/gui.md`, Components). A component is built here before any panel uses it, and
//! the snapshot tests photograph the gallery. It is a tool for developers, so its own
//! labels are not translated.

mod cells;
mod controls;
mod curves;
mod overlays;
mod rows;
mod scopes;
mod shell;
mod tokens;
mod tools_panel;

use egui::{RichText, Ui, vec2};

use crate::components::{Checks, Mark, Marker, Scale, Scope, ScopeView, SheetOutput, Zoom};
use crate::i18n::{Locale, Translator};
use crate::theme::{self, Builtin, Theme};
use crate::{set_locale, set_theme};

use cells::{SheetDemo, grid_cells, sheet};
use controls::{
    DemoSlider, button_states, controls, header_slots, slider_markers, slider_warnings,
};
use curves::mask_histogram;
use overlays::{overlays, picker_labels, pickers, view_marks};
use rows::{
    Fold, SettingsDemo, fact_lists, field_wells, fields_row, fields_rows, line_rows, rails,
    setting_rows, settings_controls, tags,
};
use scopes::{Measured, gradient, scopes_in_use};
use shell::{CursorsDemo, cursor_wells, jobs_section, shell, toolbar_customising};
use tokens::{checks, colours, icons, spacing, translation, typography};
use tools_panel::tools_panel;

pub use shell::{customising, toolbar_entries};

/// What the gallery shows: the theme and the language the developer picked.
pub struct Gallery {
    pub theme: Builtin,
    pub locale: Locale,
    /// One translator for each locale, for the translation table.
    translators: Vec<Translator>,
    /// The controls' values: the gallery stands in for the session, applying what the
    /// components report.
    demo: Demo,
}

impl Gallery {
    pub fn new(theme: Builtin) -> Self {
        Gallery {
            theme,
            locale: Locale::default(),
            translators: Locale::ALL.into_iter().map(Translator::new).collect(),
            demo: Demo::default(),
        }
    }

    /// Opens the menu button's menu on the first frame, with View expanded, as the snapshot
    /// tests photograph it. The gallery run by hand opens it only when the menu button is
    /// pressed.
    pub fn with_menu_open(mut self) -> Self {
        self.demo.open_menu = true;
        self
    }

    /// Draws the gallery's Tools panel alone, `width` points wide, as the snapshot tests
    /// photograph it at its narrowest.
    pub fn show_tools_panel(&mut self, ui: &mut Ui, width: f32) {
        let t = theme::theme(ui.ctx());
        self.demo.panel_width = Some(width);
        tools_panel(ui, &t, &mut self.demo);
    }

    /// Draws the Slider markers section alone, as the snapshot tests photograph each shape:
    /// Exposure at its minimum, its default and its maximum, and a row they drag.
    pub fn show_markers(&mut self, ui: &mut Ui) {
        slider_markers(ui, &mut self.demo);
    }

    /// Draws the rocker's forms and the header slots alone, as the snapshot tests
    /// photograph them.
    pub fn show_header_slots(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        header_slots(ui, &t, &mut self.demo);
    }

    /// Draws the Field row section alone, at `width` points, as the snapshot tests
    /// photograph it.
    pub fn show_field_wells(&mut self, ui: &mut Ui, width: f32) {
        field_wells(ui, width);
    }

    /// Draws the On-photo overlays section alone, as the snapshot tests photograph it.
    pub fn show_overlays(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        overlays(ui, &t);
    }

    /// Draws the Pickers section's labels and badges alone, as the snapshot tests
    /// photograph them.
    pub fn show_picker_labels(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        picker_labels(ui, &t);
    }

    /// Draws the View marks section alone, as the snapshot tests photograph it.
    pub fn show_view_marks(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        view_marks(ui, &t);
    }

    /// Draws the Pickers section alone, as the snapshot tests photograph it.
    pub fn show_pickers(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        pickers(ui, &t);
    }

    /// Draws the Line rows section alone, as the snapshot tests photograph it.
    pub fn show_line_rows(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        line_rows(ui, &t, &mut self.demo.reverse_all);
    }

    /// Draws the slider warnings alone, as the snapshot tests photograph them.
    pub fn show_slider_warnings(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        slider_warnings(ui, &t);
    }

    /// Draws the Toolbar's edit state alone at the page's width, as the snapshot tests
    /// photograph it at a window's widths.
    pub fn show_toolbar_customising(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        toolbar_customising(ui, &t);
    }

    /// Draws the Cursor well section alone, as the snapshot tests photograph it.
    pub fn show_cursor_well(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        cursor_wells(ui, &t, &mut self.demo.cursors);
    }

    /// Draws the Fields row section's line alone, as the snapshot tests photograph it.
    pub fn show_fields_row(&mut self, ui: &mut Ui) {
        fields_row(ui, &mut self.demo.fields, Fold::Line);
    }

    /// Draws the Fields row section's line folded, narrower than its least width, as the
    /// snapshot tests photograph it.
    pub fn show_fields_row_folded(&mut self, ui: &mut Ui) {
        fields_row(ui, &mut self.demo.fields, Fold::Folded);
    }

    /// Draws the Fields row section's line with its height given for the run, as the
    /// snapshot tests photograph it.
    pub fn show_fields_row_given(&mut self, ui: &mut Ui) {
        fields_row(ui, &mut self.demo.fields, Fold::Given);
    }

    /// Draws the sample sheet over the whole of `ui`'s room, its column at the start where
    /// `at_start` says, as the Tools panel's side, as the snapshot tests photograph it at a
    /// window's sizes. Returns what it reported, which the gallery applies too.
    pub fn show_sheet(&mut self, ui: &mut Ui, at_start: bool) -> SheetOutput<()> {
        sheet(ui, &mut self.demo.sheet, at_start, false)
    }

    /// [`Gallery::show_sheet`] as a task window's whole content
    /// ([`Sheet::in_window`](crate::components::Sheet::in_window)), its heading left to the
    /// window's title.
    pub fn show_sheet_in_window(&mut self, ui: &mut Ui, at_start: bool) -> SheetOutput<()> {
        sheet(ui, &mut self.demo.sheet, at_start, true)
    }

    /// The sample sheet's checks, as its gestures left them.
    pub fn sheet_checks(&self) -> &Checks {
        &self.demo.sheet.checks
    }

    /// Draws the Setting rows section's rows alone, at `width` points, as the snapshot
    /// tests photograph them at 296 and 440.
    pub fn show_setting_rows(&mut self, ui: &mut Ui, width: f32) {
        setting_rows(ui, width);
    }

    /// Draws the Settings controls section alone, as the snapshot tests photograph it in
    /// each theme.
    pub fn show_settings(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        settings_controls(ui, &t, &mut self.demo.settings);
    }

    /// Draws the gallery on the panel's colour, as a page of its own.
    pub fn show(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        egui::Frame::new()
            .fill(t.colors.panel)
            .inner_margin(t.spacing.l)
            .show(ui, |ui| self.page(ui));
    }

    fn page(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        ui.horizontal(|ui| {
            ui.label("Theme");
            for which in Builtin::ALL {
                if ui
                    .selectable_label(self.theme == which, which.id())
                    .clicked()
                {
                    self.theme = which;
                    set_theme(ui.ctx(), Theme::builtin(which));
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Language");
            for locale in Locale::ALL {
                if ui
                    .selectable_label(self.locale == locale, locale.native_name())
                    .clicked()
                {
                    self.locale = locale;
                    set_locale(ui.ctx(), locale);
                }
            }
        });
        ui.horizontal(|ui| {
            ui.label("Marker");
            let current = crate::components::marker(ui.ctx());
            for (which, id) in <Marker as apertrust_base::settings::Choice>::OPTIONS {
                if ui.selectable_label(current == *which, *id).clicked() {
                    crate::components::set_marker(ui.ctx(), *which);
                }
            }
        });
        checks(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Checkboxes, text buttons and icon buttons");
        button_states(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Rocker and header slots");
        header_slots(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Controls");
        controls(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Slider markers");
        slider_markers(ui, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Settings controls");
        settings_controls(ui, &t, &mut self.demo.settings);
        ui.add_space(t.spacing.l);
        heading(ui, "Tools panel");
        tools_panel(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        scopes_in_use(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Shell");
        shell(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Grid cells");
        grid_cells(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "On-photo overlays");
        overlays(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "View marks");
        view_marks(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Pickers");
        pickers(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Line rows");
        line_rows(ui, &t, &mut self.demo.reverse_all);
        ui.add_space(t.spacing.l);
        slider_warnings(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Cursor well");
        cursor_wells(ui, &t, &mut self.demo.cursors);
        ui.add_space(t.spacing.l);
        heading(ui, "Fields row");
        fields_rows(ui, &t, &mut self.demo.fields);
        ui.add_space(t.spacing.l);
        heading(ui, "Fact list");
        fact_lists(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Field row");
        for width in [296.0, 240.0] {
            field_wells(ui, width);
            ui.add_space(t.spacing.s);
        }
        ui.add_space(t.spacing.l);
        heading(ui, "Tag");
        tags(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Timeline rail");
        rails(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Jobs");
        jobs_section(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Colours");
        colours(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Type");
        typography(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Icons");
        icons(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Translation");
        translation(ui, &t, &self.translators);
        ui.add_space(t.spacing.l);
        heading(ui, "Spacing");
        spacing(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Customising the Toolbar");
        toolbar_customising(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Setting rows");
        for width in [296.0, 440.0] {
            setting_rows(ui, width);
            ui.add_space(t.spacing.s);
        }
        ui.add_space(t.spacing.l);
        heading(ui, "Sheet");
        // As wide as the page's content, under the 592 points that keep the column at 296.
        let size = vec2(560.0, 480.0);
        ui.allocate_ui(size, |ui| {
            ui.set_min_size(size);
            sheet(ui, &mut self.demo.sheet, false, false);
        });
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).heading());
}

/// The controls' sample values, one of each state the wireframe draws.
#[derive(Clone, Debug)]
struct Demo {
    sliders: Vec<DemoSlider>,
    /// The line rows' Reverse all, which dims Set from above while on.
    reverse_all: bool,
    picking: bool,
    scale: usize,
    adaptation: usize,
    /// The Blended Adaptation's kept marker, as a tool's choice has one.
    adaptation_mark: Mark,
    /// White balance's Mode, a preset row: none of its options while the light is the
    /// user's own, the box then showing Custom.
    mode: Option<usize>,
    tool: usize,
    /// Exposure's Mode switch, pasted as Automatic onto an image that is not a raw.
    exposure_mode: usize,
    camera_bias: bool,
    /// The collapsible groups ([`GROUPS`]): which are open, and their sliders' values,
    /// two to a group.
    groups: [bool; 3],
    group_sliders: Vec<DemoSlider>,
    range: usize,
    last: String,
    /// The curves: Tone curve's luminance curve, the points between its ends, and a
    /// histogram; its red curve, on a logarithmic axis, with levels.
    curve: Vec<(f32, f32)>,
    levels: (f32, f32),
    histogram: Vec<f32>,
    red_curve: Vec<(f32, f32)>,
    red_levels: (f32, f32),
    /// The tone equalizer's bands, −8 EV to +0 EV, and its mask's histograms: one that
    /// fits the bands and one that overflows them at both ends.
    bands: Vec<f32>,
    mask: (Vec<f32>, [f32; 2]),
    overflowing: (Vec<f32>, [f32; 2]),
    /// The colour equalizer's hue nodes, red to magenta, in degrees.
    hue_nodes: Vec<f32>,
    /// The Tools panel: its width (None for the theme's), its tab, whether tabs show names,
    /// which sections are open, Exposure's tab, and which section is peeking.
    panel_width: Option<f32>,
    panel_tab: usize,
    tab_names: bool,
    /// Find Tool…'s text while its field shows in the tab bar's place, from ⋮.
    finding: Option<String>,
    /// Whether its field takes the focus this frame, as it opens.
    find_focus: bool,
    open: [bool; 8],
    exposure_tab: usize,
    peeking: Option<&'static str>,
    /// The scopes: a gradient measured, and the same half as bright again from a lower black,
    /// clipping at both ends; the pinned section's view, and the five in use.
    gradient: Measured,
    clipping: Measured,
    scopes: ScopeView,
    in_use: [ScopeView; 5],
    /// The shell: whether the menu button's menu is to open by itself
    /// ([`Gallery::with_menu_open`]), the viewer bar's toggles and scale, and the Browser.
    open_menu: bool,
    proof: bool,
    zoom: Zoom,
    active: Option<usize>,
    selected: Vec<usize>,
    /// The slider markers' rows: Exposure at its minimum, its default, its maximum, and
    /// one for the snapshot tests to drag.
    markers: [f64; 4],
    /// The Settings controls' values.
    settings: SettingsDemo,
    /// The cursors' well's state, as the app keeps it.
    cursors: CursorsDemo,
    /// The fields row's width and height in pixels.
    fields: [f64; 2],
    /// The sheet's checks and its column's width, as its caller keeps them.
    sheet: SheetDemo,
    /// The header slots' tool, on or off by its rocker, and the two sections, open or not.
    rocker_on: bool,
    slot_open: [bool; 2],
}

impl Default for Demo {
    fn default() -> Self {
        Demo {
            reverse_all: false,
            sliders: vec![
                DemoSlider::new(0.42, 0.0, Mark::Auto),
                DemoSlider::new(12.0, 0.0, Mark::Kept),
                DemoSlider::new(0.0, 0.0, Mark::None),
                DemoSlider::new(5600.0, 5600.0, Mark::None),
                DemoSlider::new(215.0, 0.0, Mark::Kept),
                DemoSlider::new(-100.0, 0.0, Mark::None),
                DemoSlider::new(100.0, 0.0, Mark::None),
                DemoSlider::new(18.0, 18.0, Mark::None),
                DemoSlider::new(1600.0, 1600.0, Mark::None),
            ],
            picking: false,
            scale: 0,
            adaptation: 0,
            adaptation_mark: Mark::Kept,
            mode: None,
            tool: 0,
            exposure_mode: 1,
            camera_bias: true,
            groups: [false, false, true],
            group_sliders: vec![
                DemoSlider::new(0.0, 0.0, Mark::None),
                DemoSlider::new(100.0, 100.0, Mark::None),
                DemoSlider::new(1.0, 1.0, Mark::None),
                DemoSlider::new(-0.05, 0.0, Mark::Kept),
                DemoSlider::new(20.0, 0.0, Mark::Kept),
                DemoSlider::new(50.0, 50.0, Mark::None),
            ],
            range: 0,
            last: "nothing yet".to_owned(),
            curve: vec![(0.25, 0.19), (0.72, 0.83)],
            levels: (0.03, 0.97),
            // Two humps, as a photo's luminance might have.
            histogram: (0..96)
                .map(|i| {
                    let x = (i as f32 + 0.5) / 96.0;
                    let hump = |at: f32, width: f32| (-((x - at) / width).powi(2)).exp();
                    hump(0.28, 0.11) + 0.55 * hump(0.62, 0.16) + 0.04
                })
                .collect(),
            red_curve: vec![(0.0, 0.0), (0.08, 0.14), (0.4, 0.52), (1.0, 1.0)],
            red_levels: (0.0, 1.0),
            bands: vec![0.0, 0.15, 0.4, 0.55, 0.45, 0.1, -0.35, -0.7, -0.9],
            hue_nodes: vec![0.0, 0.0, 20.0, 45.0, 0.0, -30.0, 0.0, 0.0],
            mask: mask_histogram(false),
            overflowing: mask_histogram(true),
            panel_width: None,
            panel_tab: 1,
            tab_names: true,
            finding: None,
            find_focus: false,
            open: [true, false, false, true, false, false, false, false],
            exposure_tab: 0,
            peeking: None,
            gradient: Measured::of(gradient),
            clipping: Measured::of(|x, y| gradient(x, y).map(|c| 1.5 * c - 0.05)),
            scopes: ScopeView::default(),
            in_use: [
                ScopeView {
                    scale: Scale::Logarithmic,
                    channels: [true, true, true, true],
                    highlight_clipping: true,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Waveform,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Parade,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Vectorscope,
                    ..ScopeView::default()
                },
                ScopeView {
                    scope: Scope::Waveform,
                    ..ScopeView::default()
                },
            ],
            open_menu: false,
            proof: false,
            zoom: Zoom::Percent(400.0),
            active: Some(5),
            selected: vec![5, 6],
            markers: [-4.0, 0.0, 4.0, 1.28],
            settings: SettingsDemo::default(),
            cursors: CursorsDemo::default(),
            fields: [2048.0, 1365.0],
            sheet: SheetDemo::default(),
            rocker_on: true,
            slot_open: [false; 2],
        }
    }
}

/// The units the samples are written with, as darktable writes them.
const EV: &str = "unit-ev-value";
const PERCENT: &str = "unit-percent-value";
const DEGREES: &str = "unit-degrees-value";
const KELVIN: &str = "unit-kelvin-value";
const ISO: &str = "unit-iso-value";
