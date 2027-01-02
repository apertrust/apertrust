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
mod learn;
mod notices;
mod overlays;
mod pointers;
mod rows;
mod scopes;
mod shell;
mod tokens;
mod tools_panel;

use egui::{RichText, Ui, vec2};

use crate::components::{ButtonOrder, Checks, Marker, SheetOutput};
use crate::i18n::{Locale, Translator};
use crate::theme::{self, Builtin, Theme};
use crate::{set_locale, set_theme};

use cells::{SheetDemo, grid_cells, sheet};
use controls::{
    ControlsDemo, accent_rockers, button_states, controls, curve_points, header_slots,
    slider_curves, slider_markers, slider_tracks, slider_warnings,
};
use curves::CurvesDemo;
use overlays::{overlays, picker_labels, pickers, tone_marks, view_marks};
use pointers::{cursor_icons, hands, picker_icons, pointers, precise};
use rows::{
    Fold, Lens, RowsDemo, fact_lists, field_wells, fields_row, fields_rows, lens_row, line_rows,
    rails, setting_rows, settings_controls, tags,
};
use scopes::{ScopesDemo, scopes_in_use};
use shell::{ShellDemo, cursor_wells, jobs_section, shell, toolbar_customising};
use tokens::{checks, colours, icons, spacing, translation, typography};
use tools_panel::{PanelDemo, tool_section, tools_panel};

pub use learn::learn_panel;
pub use shell::{auto_adjust, clipping, customising, guides, overlays_button, toolbar_entries};

/// What the gallery shows: the theme and the language the developer picked.
pub struct Gallery {
    pub theme: Builtin,
    pub locale: Locale,
    /// One translator for each locale, for the translation table.
    translators: Vec<Translator>,
    /// The controls' values: the gallery stands in for the session, applying what the
    /// components report.
    demo: Demo,
    /// Whether the page ends in the Notices section.
    notices: bool,
}

impl Gallery {
    pub fn new(theme: Builtin) -> Self {
        Gallery {
            theme,
            locale: Locale::default(),
            translators: Locale::ALL.into_iter().map(Translator::new).collect(),
            demo: Demo::default(),
            notices: false,
        }
    }

    /// Ends the page with the Notices section, as the gallery run by hand does. The page's
    /// snapshots leave it out: the section has its own ([`Gallery::show_notices`]).
    pub fn with_notices(mut self) -> Self {
        self.notices = true;
        self
    }

    /// Draws the Notices section alone, as the snapshot tests photograph it in each theme
    /// and in the pseudo-locale.
    pub fn show_notices(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        notices::notices(ui, &t, &mut self.demo.last);
    }

    /// Opens the menu button's menu on the first frame, with View expanded, as the snapshot
    /// tests photograph it. The gallery run by hand opens it only when the menu button is
    /// pressed.
    pub fn with_menu_open(mut self) -> Self {
        self.demo.shell.open_menu = true;
        self
    }

    /// Lays out the sample sheet's buttons in `order`, as the snapshot tests photograph
    /// them on every platform. The gallery run by hand lays them out in the platform's.
    pub fn with_button_order(mut self, order: ButtonOrder) -> Self {
        self.demo.sheet.order = order;
        self
    }

    /// Draws the gallery's Tools panel alone, `width` points wide, as the snapshot tests
    /// photograph it at its narrowest.
    pub fn show_tools_panel(&mut self, ui: &mut Ui, width: f32) {
        let t = theme::theme(ui.ctx());
        self.demo.panel.width = Some(width);
        tools_panel(ui, &t, &mut self.demo);
    }

    /// Draws a tool's section alone, open, at the width `ui` gives, as the snapshot tests
    /// photograph it in Touch mode: its header with a rocker, sliders, a choice, a switch,
    /// a collapsible group and end items.
    pub fn show_tool_section(&mut self, ui: &mut Ui) {
        tool_section(ui);
    }

    /// Draws the Slider markers section alone, as the snapshot tests photograph each shape:
    /// Exposure at its minimum, its default and its maximum, and a row they drag.
    pub fn show_markers(&mut self, ui: &mut Ui) {
        slider_markers(ui, &mut self.demo.controls);
    }

    /// Draws the rocker's forms and the header slots alone, as the snapshot tests
    /// photograph them.
    pub fn show_header_slots(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        header_slots(ui, &t, &mut self.demo.controls);
    }

    /// Draws the rocker with Accent colour on rockers on alone, as the snapshot tests
    /// photograph it.
    pub fn show_accent_rockers(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        accent_rockers(ui, &t);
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

    /// Draws the Tone marks section alone, as the snapshot tests photograph it.
    pub fn show_tone_marks(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        tone_marks(ui, &t);
    }

    /// Draws the Pickers section's labels and badges alone, as the snapshot tests
    /// photograph them.
    pub fn show_picker_labels(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        picker_labels(ui, &t);
    }

    /// Draws the Pointers section's hands alone, as the snapshot tests photograph them.
    pub fn show_pointer_hands(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        hands(ui, &t);
    }

    /// Draws the Pointers section's precise pointer in `palette` alone, at 1x and 2x, as the
    /// snapshot tests photograph it.
    pub fn show_precise_pointers(&mut self, ui: &mut Ui, palette: crate::pointer::Palette) {
        let t = theme::theme(ui.ctx());
        precise(ui, &t, palette, &[1.0, 2.0]);
    }

    /// Draws the Pointers section's Geometry cursors' icons in `palette` alone, at 1x and 2x,
    /// as the snapshot tests photograph them.
    pub fn show_cursor_pointers(&mut self, ui: &mut Ui, palette: crate::pointer::Palette) {
        let t = theme::theme(ui.ctx());
        cursor_icons(ui, &t, palette, &[1.0, 2.0]);
    }

    /// Draws the Pointers section's pickers' pipettes in `palette` alone, at 1x and 2x, as the
    /// snapshot tests photograph them.
    pub fn show_picker_pointers(&mut self, ui: &mut Ui, palette: crate::pointer::Palette) {
        let t = theme::theme(ui.ctx());
        picker_icons(ui, &t, palette, &[1.0, 2.0]);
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
        line_rows(ui, &t, &mut self.demo.rows.reverse_all);
    }

    /// Draws the slider curves alone, as the snapshot tests photograph them: Focal length on
    /// darktable's log curve and Aspect adjust on a curve of its own.
    pub fn show_slider_curves(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        slider_curves(ui, &t, &mut self.demo.controls);
    }

    /// Draws the painted tracks alone, as the snapshot tests photograph them: Temperature's
    /// and Tint's, enabled and disabled.
    pub fn show_slider_tracks(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        slider_tracks(ui, &t);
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

    /// Draws the Shell section alone, as the snapshot tests photograph it in Touch mode: the
    /// Toolbar, as the title bar with the menu button's menu and the caption buttons, the
    /// viewer bar and the Browser with its bar.
    pub fn show_shell(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        shell(ui, &t, &mut self.demo);
    }

    /// Draws the Cursor well section alone, as the snapshot tests photograph it.
    pub fn show_cursor_well(&mut self, ui: &mut Ui) {
        let t = theme::theme(ui.ctx());
        cursor_wells(ui, &t, &mut self.demo.shell.cursors);
    }

    /// Draws the Fields row section's line alone, as the snapshot tests photograph it.
    pub fn show_fields_row(&mut self, ui: &mut Ui) {
        fields_row(ui, &mut self.demo.rows.fields, Fold::Line);
    }

    /// Draws the Fields row section's line folded, narrower than its least width, as the
    /// snapshot tests photograph it.
    pub fn show_fields_row_folded(&mut self, ui: &mut Ui) {
        fields_row(ui, &mut self.demo.rows.fields, Fold::Folded);
    }

    /// Draws the Fields row section's line with its height given for the run, as the
    /// snapshot tests photograph it.
    pub fn show_fields_row_given(&mut self, ui: &mut Ui) {
        fields_row(ui, &mut self.demo.rows.fields, Fold::Given);
    }

    /// Draws the lens line, Lens Correction's focal length, aperture and distance, alone, as
    /// the snapshot tests photograph it.
    pub fn show_lens_row(&mut self, ui: &mut Ui) {
        lens_row(ui, &mut self.demo.rows.lens, Lens::Line);
    }

    /// Draws the lens line for a photo that records no focal length or aperture, in the
    /// warning state, as the snapshot tests photograph it.
    pub fn show_lens_row_unknown(&mut self, ui: &mut Ui) {
        lens_row(ui, &mut self.demo.rows.lens, Lens::Unknown);
    }

    /// Draws the lens line folded, narrower than its least width, as the snapshot tests
    /// photograph it.
    pub fn show_lens_row_folded(&mut self, ui: &mut Ui) {
        lens_row(ui, &mut self.demo.rows.lens, Lens::Folded);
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
        settings_controls(ui, &t, &mut self.demo.rows.settings);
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
        header_slots(ui, &t, &mut self.demo.controls);
        ui.add_space(t.spacing.l);
        heading(ui, "Controls");
        controls(ui, &t, &mut self.demo);
        ui.add_space(t.spacing.l);
        heading(ui, "Slider markers");
        slider_markers(ui, &mut self.demo.controls);
        ui.add_space(t.spacing.l);
        heading(ui, "Curve points");
        curve_points(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Settings controls");
        settings_controls(ui, &t, &mut self.demo.rows.settings);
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
        line_rows(ui, &t, &mut self.demo.rows.reverse_all);
        ui.add_space(t.spacing.l);
        slider_warnings(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Cursor well");
        cursor_wells(ui, &t, &mut self.demo.shell.cursors);
        ui.add_space(t.spacing.l);
        heading(ui, "Fields row");
        fields_rows(ui, &t, &mut self.demo.rows.fields);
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
        ui.add_space(t.spacing.l);
        heading(ui, "Slider curves");
        slider_curves(ui, &t, &mut self.demo.controls);
        ui.add_space(t.spacing.l);
        heading(ui, "Learn");
        learn::learn(ui);
        ui.add_space(t.spacing.l);
        heading(ui, "Pointers");
        pointers(ui, &t);
        ui.add_space(t.spacing.l);
        heading(ui, "Tone marks");
        tone_marks(ui, &t);
        if self.notices {
            ui.add_space(t.spacing.l);
            heading(ui, "Notices");
            notices::notices(ui, &t, &mut self.demo.last);
        }
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.label(RichText::new(text).heading());
}

/// The components' sample values, one of each state the wireframe draws, each family's
/// beside its demos.
#[derive(Clone, Debug)]
struct Demo {
    /// What a component reported last, which Controls shows.
    last: String,
    controls: ControlsDemo,
    curves: CurvesDemo,
    panel: PanelDemo,
    scopes: ScopesDemo,
    shell: ShellDemo,
    rows: RowsDemo,
    /// The sheet's checks and its column's width, as its caller keeps them.
    sheet: SheetDemo,
}

impl Default for Demo {
    fn default() -> Self {
        Demo {
            last: "nothing yet".to_owned(),
            controls: ControlsDemo::default(),
            curves: CurvesDemo::default(),
            panel: PanelDemo::default(),
            scopes: ScopesDemo::default(),
            shell: ShellDemo::default(),
            rows: RowsDemo::default(),
            sheet: SheetDemo::default(),
        }
    }
}

/// The units the samples are written with, as darktable writes them.
const EV: &str = "unit-ev-value";
const PERCENT: &str = "unit-percent-value";
const DEGREES: &str = "unit-degrees-value";
const KELVIN: &str = "unit-kelvin-value";
const ISO: &str = "unit-iso-value";
