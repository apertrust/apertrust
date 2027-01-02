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

//! The app's tests, by what they test, beside the harnesses they share (`benches`).

use std::collections::HashMap;

use super::*;
use crate::app::browser::{browser_count, browser_menu, cell_thumb, made_active};
use crate::app::cards::import_free;
use crate::app::dialogs::take_dialogs;
use crate::app::edit::{completes, enable_change, sent, tool_action_change};
use crate::app::start::{
    OVER_NO_WINDOW, StartCloses, StartShape, in_start, opened, reveals_for, shows_start,
    start_closes, start_shape,
};
use crate::app::tools_panel::{edit_tab, history_alone, only_history, utility_section};
use crate::app::turn::{cache_commands, changed, not_saved_words};
use crate::menus::{Opened, context_popup};
use crate::mirror::pending::Pending;
use crate::mirror::{Reaction, reported, show};
use crate::opening::{
    FolderChange, change_folder, choose_folder, close, fit_view, forget_last, open_alone,
    open_folder, open_listed, reopened, told_apart,
};
use crate::testing::dialog_host::FakeHost;
use crate::testing::opening::{
    any_zoom, at_with_its_photo, fitted, folder_opened, kept_last, last, listed, sender, told_alone,
};
use crate::testing::paths::rooted;
use crate::testing::platform::Standing;
use crate::testing::session::Recorded;
use crate::tool_panel::Change;
use crate::viewer::{
    area_size, marks_opacity, paint_picture, pan_photo, photo_layers, photo_point, photo_room,
    photo_view_words, picture_shows, place_photo, view_rendering, viewer_menu, viewer_words,
    whole_photo, zoom_live_region, zoom_photo, zoomed_whole,
};
use crate::window::window_shadow;
use apertrust_display::DoubleClick;
use apertrust_engine::session::library::Source;
use apertrust_engine::session::{
    CacheCommand, ControlValue, Event, Graphs, LibraryEvent, Mark, Photo, PhotoModeCommand,
    PhotoModeKind, PhotoModeOn, PhotoModeRef, PickKeys, SessionError, StepSource, Values,
};
use apertrust_engine::view::FramePlace;
use apertrust_plugin::ImageContext;
use apertrust_tools::{PickerKind, ProcessingTool};
use apertrust_ui::components;
use apertrust_ui::components::{
    Browser, BrowserAction, BrowserEdgeAction, Margin, PanelBody, PhotoFrame, PickerAction, Placed,
    SaveState, Section, SliderRow, Thumb, Toggle, ViewerBar,
};
use apertrust_ui::popup;
use benches::{
    ADJUST, Bench, CARRIED, COLLECTIONS, Dialogged, EXTENT, Editing, FREEHAND_ROTATION, GEOMETRY,
    HISTORY, OPEN_PHOTO, PHOTOS, SPOT, SPOT_PICKER, Thumbnail, ToolsPanel, ZOOM_ROOM, alt,
    alt_with, answer_alert, apart, asked_alerts, bench, bench_drawing_the_photo,
    bench_drawing_the_photo_stepping, bench_given, bench_given_in, bench_in, bench_on,
    bench_started_in, bench_with, chroma_grid_at, closing, commanded, compresses, covered,
    default_enabled, default_tools, dialogged, dialogged_on, drag, draws_no_photo, editing,
    editing_state, effects_tab, empty_point, end_export, essentials, export_command, exported,
    exposure_slider, focus_in_dialog, focused, focused_name, frame, gestures, graph_says_in,
    has_button, helped, helped_on, history_ending, hooked_frame, kept, kept_bench, kept_tab, keyed,
    live, live_bench, menu_line, menu_open, metadata_bench, near, offs, on_toolbar,
    one_tool_at_a_time, opened_on, oriented, photo_at, photo_rect, photo_values, picker_commands,
    pointer, pointer_at, press, press_action, press_close_button, press_in_frame,
    press_keys_in_frame, processing, quick_bench, revealed, revealed_with, right_click_at,
    run_frame, scopes_sent, set_in, set_in_settings, share, show_toolbar, shown_id, spot_on,
    start_export, stopped, strip_curve, tell_empty_metadata, thumbnail, title_typed, titles, told,
    told_marks, told_on, toolbar, tools_opened, tools_panel, tools_panel_in, tools_panel_localised,
    turned, type_title, viewed_only, well, with_alerts, with_drawn_alerts, zoomed_shell, zoomed_to,
};
use egui::accesskit::{Action, ActionData, ActionRequest, Role, Toggled};
use egui::{Key, Modifiers};
use egui_kittest::Harness;
use egui_kittest::kittest::{NodeT as _, Queryable as _};
use std::path::Path;
use std::time::Duration;

mod accent;
mod agx_page;
mod arrows_kept;
mod auto_adjust;
pub(crate) mod benches;
mod bottom_sheet;
mod browser_grid;
mod browser_selection;
mod browser_shown;
mod clipping_warnings;
mod colour_equalizer_page;
mod context_menus;
mod crop;
mod crop_frame;
mod crop_turns;
mod cursor_well;
mod curves_histograms;
mod curves_pickers;
mod customise_workspace;
mod customising;
mod dialog_windows;
mod disk_cache;
mod display_colour;
mod drag_blend;
mod drops;
mod editing;
mod expand_all_tools;
mod export_alerts;
mod find_tool;
mod frame_steps;
mod freehand_rotation;
mod freehand_rotation_gestures;
mod geometry_pointers;
mod graph_histograms;
mod grid_edge_drag;
mod guide_layout;
mod guide_screenshots;
mod guides_list;
mod help_feedback;
mod help_guide;
mod help_places;
mod history_tab;
mod import_window;
mod keys;
mod learn_panel;
mod lens_bench;
mod lens_fields;
mod lens_list_rows;
mod lens_warning_lines;
mod level_grid;
mod levels_histogram;
mod levels_page;
mod levels_pickers;
mod lost_device;
mod menu_bar;
mod more_line;
mod moved_frame;
mod one_shot_pickers;
mod open_folders;
mod opening;
mod panel_positions;
mod panning;
mod photo_opening;
mod picker_pointers;
mod picker_settings;
mod pointers;
mod preset_failures;
mod preset_rows;
mod quitting;
mod reading;
mod release_files;
mod reset_cursors;
mod reveals;
mod rocker_accent;
mod sample_photos;
mod scopes_section;
mod second_start;
mod select_mode;
mod session_notices;
mod settings_kept;
mod setup_pending;
mod sigmoid_page;
mod slider_popup;
mod start_window;
mod straighten;
mod switching;
mod temperature_scale;
mod thumbnail_shape;
mod tool_layout;
mod tool_views;
mod toolbar_list;
mod toolbar_overflow;
mod tools_panel;
mod tools_panel_shown;
mod touch_mode;
mod touch_photo;
mod touch_presses;
mod turn_cursors;
mod undo_redo;
pub(crate) mod update_check;
mod viewer_overlays;
mod welcome;
mod welcome_again;
mod welcome_samples;
mod welcome_touch;
mod white_balance;
mod window_frame;
mod window_layout;
mod window_place;
mod worked_fields;
mod zoom_interim;
mod zooming;
