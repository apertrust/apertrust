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

//! Themes: every colour, size and duration a component uses, named by its role (a
//! token), and read from TOML (`docs/gui.md`, decision 36).
//!
//! Four themes are built in: dark, the default, grey, light and high contrast. A user's
//! theme file names one of them in `extends` and overrides any of its tokens. Every theme is
//! checked when it loads: text against its backgrounds for WCAG AA contrast, and the
//! photo's surround for neutrality. A theme that fails still loads; the issues name the
//! tokens. The accent's family follows another accent through the theme's rules
//! ([`Theme::with_accent`]).

use std::fmt;
use std::sync::Arc;

use apertrust_base::settings::Choice;
use egui::{Color32, CornerRadius, Id, Stroke, TextStyle, vec2};
use serde::{Deserialize, Serialize};

use crate::Mode;

pub use accent::OFFERED_ACCENTS;
pub use font_sizes::FontSizes;
pub use hex::{read_rgb, write_rgb};
pub use holding::{holding, line_height};

mod accent;
mod font_sizes;
mod holding;
mod oklch;

/// The built-in themes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum Builtin {
    /// A neutral dark grey, the default.
    #[default]
    Dark,
    /// darktable's elegant grey: a middle-grey surround, panels a step darker.
    Grey,
    Light,
    HighContrast,
}

impl Builtin {
    pub const ALL: [Builtin; 4] = [
        Builtin::Dark,
        Builtin::Grey,
        Builtin::Light,
        Builtin::HighContrast,
    ];

    /// The name a theme file's `extends` uses, and settings keep ([`Choice`]).
    pub const fn id(self) -> &'static str {
        match self {
            Builtin::Dark => "dark",
            Builtin::Grey => "grey",
            Builtin::Light => "light",
            Builtin::HighContrast => "high-contrast",
        }
    }

    fn source(self) -> &'static str {
        match self {
            Builtin::Dark => include_str!("../../../data/themes/dark.toml"),
            Builtin::Grey => include_str!("../../../data/themes/grey.toml"),
            Builtin::Light => include_str!("../../../data/themes/light.toml"),
            Builtin::HighContrast => include_str!("../../../data/themes/high-contrast.toml"),
        }
    }

    fn from_id(id: &str) -> Option<Builtin> {
        Builtin::ALL.into_iter().find(|b| b.id() == id)
    }
}

/// The theme setting's options (decision 43), by the names theme files use.
impl Choice for Builtin {
    const OPTIONS: &'static [(Builtin, &'static str)] = &[
        (Builtin::Dark, Builtin::Dark.id()),
        (Builtin::Grey, Builtin::Grey.id()),
        (Builtin::Light, Builtin::Light.id()),
        (Builtin::HighContrast, Builtin::HighContrast.id()),
    ];
}

/// The Viewer's backgrounds: six neutral greys from black to white, the same in
/// every theme (`docs/gui.md`, The background). Black, Very dark, Dark and Medium are
/// within ISO 12646's limit for judging colour, at most a fifth of white's luminance.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Background {
    Black,
    VeryDark,
    Dark,
    Medium,
    Light,
    White,
}

impl Background {
    pub const ALL: [Background; 6] = [
        Background::Black,
        Background::VeryDark,
        Background::Dark,
        Background::Medium,
        Background::Light,
        Background::White,
    ];

    /// Its grey, R = G = B, so its chromaticity is the display's white: 0%, 1%, 2.6%, 18%,
    /// 50% and 100% of white's luminance.
    pub const fn grey(self) -> Color32 {
        let v = match self {
            Background::Black => 0x00,
            Background::VeryDark => 0x19,
            Background::Dark => 0x2D,
            Background::Medium => 0x77,
            Background::Light => 0xBC,
            Background::White => 0xFF,
        };
        Color32::from_rgb(v, v, v)
    }

    /// The one whose grey `colour` is: a theme's own surround, as its menu shows checked.
    pub fn of(colour: Color32) -> Option<Background> {
        Background::ALL.into_iter().find(|b| b.grey() == colour)
    }
}

/// The background setting's options (decision 43).
impl Choice for Background {
    const OPTIONS: &'static [(Background, &'static str)] = &[
        (Background::Black, "black"),
        (Background::VeryDark, "very-dark"),
        (Background::Dark, "dark"),
        (Background::Medium, "medium"),
        (Background::Light, "light"),
        (Background::White, "white"),
    ];
}

/// A full set of tokens.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Theme {
    /// The theme's name in code and in settings; the interface shows a translated one.
    pub name: String,
    /// Whether egui's own widgets start from its dark visuals.
    pub dark: bool,
    pub colors: Colors,
    pub text: TextSizes,
    pub spacing: Spacing,
    pub sizes: Sizes,
    pub shape: Shape,
    pub overlay: OverlaySizes,
    pub about: AboutSizes,
    pub elevation: Elevation,
    pub motion: Motion,
    /// The built-in theme this one is or extends, whatever it is named; none for a theme
    /// file that extends none. The high-contrast theme's own rules follow it.
    #[serde(skip)]
    base: Option<Builtin>,
    /// How the accent's family is made, from the theme's own accent or another.
    #[serde(skip)]
    family: accent::Family,
}

/// Colours by role, authored in sRGB as `#RRGGBB` or `#RRGGBBAA`.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Colors {
    /// The Toolbar, the viewer bar and the Browser. The same as the panel in the
    /// dark, light and high-contrast themes, so regions part by separators, not by tone; a
    /// step darker in the grey theme.
    #[serde(with = "hex")]
    pub surface: Color32,
    /// The Tools panel and its sections.
    #[serde(with = "hex")]
    pub panel: Color32,
    /// A dialog's header, its title bar and the toolbar under it, a shade darker than
    /// `panel`, with no line between them and the page: the Settings dialog's.
    #[serde(with = "hex")]
    pub dialog_header: Color32,
    /// Menus and popovers, a step above the ground; dialog windows sit on `panel`.
    #[serde(with = "hex")]
    pub raised: Color32,
    /// Over the window under About, Apertrust's own modal: translucent, so the window shows
    /// through, dimmed. Also the drop shadow round the dialog host's windows on Wayland.
    #[serde(with = "hex")]
    pub scrim: Color32,
    /// Value fields, choice lists and other wells.
    #[serde(with = "hex")]
    pub sunken: Color32,
    /// A field row's well under the pointer (decision 110): a step from `sunken`.
    #[serde(with = "hex")]
    pub sunken_hover: Color32,
    /// The hairline inside a text input under the pointer: neutral, never the accent, so it
    /// is never taken for focus; 3:1 against `sunken` and `sunken_hover`, which a field row's
    /// well takes under the pointer with it.
    #[serde(with = "hex")]
    pub input_hover_border: Color32,
    /// Around the photo in Edit and Compare. Neutral grey only, so it never tints how a
    /// colour is judged.
    #[serde(with = "hex")]
    pub photo_surround: Color32,
    /// Text on a dark surround, such as the file name and exposure under the photo; read
    /// through [`Colors::text_on_surround`], which picks it or `surround_text_on_light`.
    #[serde(with = "hex")]
    pub surround_text: Color32,
    /// Text on a light surround, from Medium up ([`Background`]).
    #[serde(with = "hex")]
    pub surround_text_on_light: Color32,
    /// The lesser marks on the surround, `text_secondary`'s place there: the caption's
    /// stars and Reject outlined while off, a star's preview, the ring round a label whose
    /// colour reads under 3:1 on it (`docs/gui.md`, The caption under the photo). Held to
    /// 3:1 against `photo_surround`, which the light themes' mid grey fails with
    /// `text_secondary`; [`Theme::with_background`] keeps it so on each [`Background`].
    #[serde(with = "hex")]
    pub surround_text_secondary: Color32,
    #[serde(with = "hex")]
    pub text: Color32,
    /// Text that stands out from `text`: the active photo's name under its thumbnail; an
    /// icon button's icon under the pointer and while on (decision 81).
    #[serde(with = "hex")]
    pub text_strong: Color32,
    /// Summaries, captions, labels of lesser weight.
    #[serde(with = "hex")]
    pub text_secondary: Color32,
    #[serde(with = "hex")]
    pub text_disabled: Color32,
    /// Text on an accent fill.
    #[serde(with = "hex")]
    pub text_on_accent: Color32,
    #[serde(with = "hex")]
    pub border: Color32,
    /// The faint edge of a menu, drawn popup or tooltip.
    #[serde(with = "hex")]
    pub menu_edge: Color32,
    /// The soft shadow under a menu, drawn popup or tooltip.
    #[serde(with = "hex")]
    pub menu_shadow: Color32,
    /// The edge of a control that is only an outline at rest, as an unticked checkbox: 3:1
    /// against the panel and the well it is drawn on.
    #[serde(with = "hex")]
    pub control_outline: Color32,
    /// The plate of what is pressed (`docs/gui.md`, Checkboxes, text buttons and icon
    /// buttons): a text button's at rest, and a quiet button's under the pointer.
    /// A step apart from `sunken`, `panel` and `raised` alike, so it reads on any ground.
    #[serde(with = "hex")]
    pub button: Color32,
    /// A text button's plate under the pointer, a step further from the ground; an
    /// unticked checkbox's fill there.
    #[serde(with = "hex")]
    pub button_hover: Color32,
    /// A text button's words on `button_hover`, and egui's own widgets' under the pointer:
    /// `text` in the dark, light and high-contrast themes; `text_strong` in the grey theme,
    /// whose lighter hover plate leaves `text` under 4.5:1.
    #[serde(with = "hex")]
    pub text_on_button_hover: Color32,
    /// Any plate while pressed, a step back towards the ground; an unticked checkbox's fill
    /// then.
    #[serde(with = "hex")]
    pub button_pressed: Color32,
    /// The edge round every plate: transparent, so none, where plates part from the ground
    /// by their tone; white in the high-contrast theme, whose grounds are all black, where
    /// it also outlines an icon button under the pointer (decision 81).
    #[serde(with = "hex")]
    pub button_edge: Color32,
    /// A ticked checkbox's fill: neutral, never the accent.
    #[serde(with = "hex")]
    pub check: Color32,
    /// A ticked checkbox under the pointer.
    #[serde(with = "hex")]
    pub check_hover: Color32,
    /// A ticked checkbox pressed.
    #[serde(with = "hex")]
    pub check_pressed: Color32,
    /// The tick on a ticked checkbox.
    #[serde(with = "hex")]
    pub check_mark: Color32,
    /// A tool's rocker while the tool is off (decision 115): its paddle's grey at rest, on
    /// its `sunken` track, and in high contrast its outline's too, a rocker On or Fixed
    /// taking `text`. Neutral, never the accent, and as dim as 3:1 against the panel and
    /// the track allow.
    #[serde(with = "hex")]
    pub rocker: Color32,
    /// The rocker's ground in high contrast, whose plates have an edge: under its paddle
    /// and its outline, where the other themes draw a filled track.
    #[serde(with = "hex")]
    pub rocker_ground: Color32,
    /// I and O on the rocker's paddle.
    #[serde(with = "hex")]
    pub rocker_mark: Color32,
    /// Lines inside a control: a plot's grid, a tab row's rule.
    #[serde(with = "hex")]
    pub divider: Color32,
    /// Between regions and between sections: darker than the surfaces on either side, so
    /// they read as a gap, not a drawn line.
    #[serde(with = "hex")]
    pub separator: Color32,
    /// The fill of a primary button, a dialog's one.
    #[serde(with = "hex")]
    pub accent: Color32,
    /// A primary button under the pointer.
    #[serde(with = "hex")]
    pub accent_hover: Color32,
    /// A primary button pressed.
    #[serde(with = "hex")]
    pub accent_pressed: Color32,
    /// Accent-coloured text and marks on the panel: a selected tab, a link, an icon
    /// button's icon while held down (decision 81).
    #[serde(with = "hex")]
    pub accent_text: Color32,
    /// Behind something selected.
    #[serde(with = "hex")]
    pub accent_subtle: Color32,
    #[serde(with = "hex")]
    pub focus_ring: Color32,
    /// Behind selected text.
    #[serde(with = "hex")]
    pub selection: Color32,
    /// Behind selected text in a value field: neutral, since typing a value is no mode.
    #[serde(with = "hex")]
    pub field_selection: Color32,
    /// The band behind a row under the pointer: a choice row, a slider's value, a list's
    /// line. A button under the pointer takes a plate instead (`button`).
    #[serde(with = "hex")]
    pub hover: Color32,
    /// Behind the chosen line of a menu or dropdown: neutral, never the accent.
    #[serde(with = "hex")]
    pub menu_hover: Color32,
    /// The words, key and marks of the chosen line on `menu_hover`: `text_strong` in the
    /// dark, grey and light themes; dark on a light band in high contrast, as the system's own
    /// high-contrast mode draws it.
    #[serde(with = "hex")]
    pub text_on_menu_hover: Color32,
    /// Behind the chosen line of a list of places, as the Settings dialog's chosen page:
    /// apart from both `sunken`, the list's ground, and `hover`.
    #[serde(with = "hex")]
    pub list_chosen: Color32,
    /// Behind the window's close button under the pointer, where the app draws the
    /// window's caption buttons: red, as the systems draw it, whatever the theme.
    #[serde(with = "hex")]
    pub close_hover: Color32,
    /// The close button's icon on `close_hover`.
    #[serde(with = "hex")]
    pub text_on_close_hover: Color32,
    /// The circle behind a caption button in Linux's style under the pointer, as
    /// libadwaita's window controls draw it: `text` at 15% over the Toolbar's `surface`;
    /// nothing behind the button at rest. Close takes it too, never red. Seen at 3:1
    /// against `surface` in high contrast, where it carries the button's edge.
    #[serde(with = "hex")]
    pub caption_plate_hover: Color32,
    /// The same circle held down: `text` at 30% over `surface`.
    #[serde(with = "hex")]
    pub caption_plate_pressed: Color32,
    #[serde(with = "hex")]
    pub slider_track: Color32,
    /// The part of a plain track moved from the default.
    #[serde(with = "hex")]
    pub slider_fill: Color32,
    #[serde(with = "hex")]
    pub slider_handle: Color32,
    /// Around the handle, so it reads on colour tracks: the panel's colour.
    #[serde(with = "hex")]
    pub slider_handle_outline: Color32,
    /// The handle under the pointer.
    #[serde(with = "hex")]
    pub slider_handle_hover: Color32,
    /// A border just inside the handle's edge while it is dragged.
    #[serde(with = "hex")]
    pub slider_handle_active: Color32,
    /// ● on a slider you have kept.
    #[serde(with = "hex")]
    pub kept_marker: Color32,
    /// A scroll bar's thumb on its `sunken` track: quiet, about 2.5:1 against the track in
    /// the dark, grey and light themes, so that a scroll bar is never bright.
    #[serde(with = "hex")]
    pub scroll_thumb: Color32,
    /// The thumb under the pointer: a clear step up, and at least 3:1 against the track.
    #[serde(with = "hex")]
    pub scroll_thumb_hover: Color32,
    /// The thumb while dragged: another step up.
    #[serde(with = "hex")]
    pub scroll_thumb_active: Color32,
    /// Text naming a colour channel's value: the viewer bar's red, green and blue under
    /// the cursor. Readable on the bars, so lighter than the scopes' channel colours in
    /// dark.
    #[serde(with = "hex")]
    pub channel_red: Color32,
    #[serde(with = "hex")]
    pub channel_green: Color32,
    #[serde(with = "hex")]
    pub channel_blue: Color32,
    /// A histogram behind a control's graph, as the tone equalizer's mask behind its bands:
    /// translucent, at darktable's weight, its `inset_histogram`, 50% of its grey 65.
    #[serde(with = "hex")]
    pub graph_histogram: Color32,
    #[serde(with = "hex")]
    pub warning: Color32,
    #[serde(with = "hex")]
    pub error: Color32,
    #[serde(with = "hex")]
    pub success: Color32,
    /// The clipping overlays on the photo, which users may change for their colour vision.
    #[serde(with = "hex")]
    pub clip_shadows: Color32,
    #[serde(with = "hex")]
    pub clip_highlights: Color32,
    /// Colours the output profile cannot hold, which none of its channels' clipping shows.
    #[serde(with = "hex")]
    pub clip_gamut: Color32,
    /// A layer's mask over the photo.
    #[serde(with = "hex")]
    pub mask_overlay: Color32,
    /// The checkerboard a tool's view lays the photo over where what it shows does not
    /// reach, Colour Balance's Show eyes (decision 138): darktable's two colours, white
    /// and its 0.18 grey, #767676 in sRGB, the first square at the photo's top-left
    /// `checkerboard_dark`. The session renders it as the photo's colours, so it is no
    /// interface colour: the same in every theme.
    #[serde(with = "hex")]
    pub checkerboard_light: Color32,
    #[serde(with = "hex")]
    pub checkerboard_dark: Color32,
    /// The on-photo overlay's line (`docs/gui.md`, On-photo overlays): white at 80%, drawn
    /// over `overlay_halo`, so a mark reads on any photo with no colour of the interface's;
    /// a label's text too. darktable's picker line (`src/views/darkroom.c:447`).
    #[serde(with = "hex")]
    pub overlay_line: Color32,
    /// The black at 40% under the overlay's line, three times its width, and round a
    /// label's text (`darkroom.c:437-438`).
    #[serde(with = "hex")]
    pub overlay_halo: Color32,
    /// The photo outside a crop area on it: darktable's grey at 20%, laid at 80%
    /// (`ashift.c:4178-4179`).
    #[serde(with = "hex")]
    pub overlay_dim: Color32,
    /// A frame's handle while it is dragged: full white, over its black
    /// (`docs/gui.md`, On-photo overlays).
    #[serde(with = "hex")]
    pub overlay_held: Color32,
    /// The plate under a mark's words in its centre ([`crate::overlay::Overlay::centred_label`]):
    /// #1E1E1E at 90%, dark in every theme as the overlay is, so every line on it reaches
    /// 4.5:1 even over a white photo; the high-contrast theme's black at 95%, 7:1.
    #[serde(with = "hex")]
    pub overlay_plate: Color32,
    /// A mark's words on `overlay_plate`: the first line in `overlay_text`, #E6E6E6, the
    /// rest in `overlay_text_secondary`, #A0A0A0.
    #[serde(with = "hex")]
    pub overlay_text: Color32,
    #[serde(with = "hex")]
    pub overlay_text_secondary: Color32,
    /// The ring round a selected photo's cell in the Browser, and round the active one
    /// in a thicker line: the icons' grey (`text_secondary`), never the accent, so the cell's
    /// own colours are not judged against it; the high-contrast theme's brighter.
    #[serde(with = "hex")]
    pub frame_ring: Color32,
    /// Under a cell's marks where they lie over the photo: dark in every theme, 60% black,
    /// so white marks read on any photo.
    #[serde(with = "hex")]
    pub thumb_scrim: Color32,
    /// Marks and text on `thumb_scrim`.
    #[serde(with = "hex")]
    pub text_on_thumb_scrim: Color32,
    /// The warning mark on `thumb_scrim`, the same in every theme, as the scrim is: an
    /// edit file that could not be read.
    #[serde(with = "hex")]
    pub warning_on_thumb_scrim: Color32,
    /// The hairline above a header tooltip's link: white at 14% in the dark themes, the
    /// light theme's `divider`.
    #[serde(with = "hex")]
    pub about_rule: Color32,
    /// A header tooltip's tags, the pill saying where a tool works, told apart by their
    /// lightness as well as their hue: Raw data a neutral grey, Captured light a blue
    /// green, Final tones a violet, and Captured light → Final tones the one running into
    /// the other (`about_tag_scene` to `about_tag_display`). Each with its text.
    #[serde(with = "hex")]
    pub about_tag_raw: Color32,
    #[serde(with = "hex")]
    pub about_tag_raw_text: Color32,
    #[serde(with = "hex")]
    pub about_tag_scene: Color32,
    #[serde(with = "hex")]
    pub about_tag_scene_text: Color32,
    #[serde(with = "hex")]
    pub about_tag_display: Color32,
    #[serde(with = "hex")]
    pub about_tag_display_text: Color32,
    /// The text of the tag that runs from Captured light to Final tones, on both its ends.
    #[serde(with = "hex")]
    pub about_tag_scene_to_display_text: Color32,
    /// Under the Before and After labels and the turn badge a header tooltip's photo
    /// carries: black at 55% in every theme, with its text.
    #[serde(with = "hex")]
    pub about_photo_label: Color32,
    #[serde(with = "hex")]
    pub about_photo_label_text: Color32,
    /// darktable's colour labels, in its order (red, yellow, green, blue, purple): the
    /// circle under a thumbnail and the marks of its list. Readable as a control on the
    /// panels in each theme.
    #[serde(with = "hex")]
    pub label_red: Color32,
    #[serde(with = "hex")]
    pub label_yellow: Color32,
    #[serde(with = "hex")]
    pub label_green: Color32,
    #[serde(with = "hex")]
    pub label_blue: Color32,
    #[serde(with = "hex")]
    pub label_purple: Color32,
}

/// Type sizes in points, before scaling. The weights are fonts of their own
/// ([`crate::fonts`]).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TextSizes {
    pub body: f32,
    pub small: f32,
    pub caption: f32,
    /// About's version line, and the other titles outside a section's header.
    pub title: f32,
    /// A tool's title in its section header.
    pub section_title: f32,
    pub heading: f32,
}

/// The spacing scale, in points.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Spacing {
    pub xxs: f32,
    pub xs: f32,
    pub s: f32,
    pub m: f32,
    pub l: f32,
    pub xl: f32,
    pub xxl: f32,
    /// Between a section header's buttons, every pair alike: 4 points.
    pub section_button_gap: f32,
}

/// Fixed sizes, in points: the wireframe's grid. Touch mode has its own values for some
/// ([`Theme::in_mode`]).
#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Sizes {
    pub row: f32,
    /// A line of a menu or a list the popup service draws, a dropdown's included: a row
    /// high in Standard, 44 in Touch mode.
    pub menu_line: f32,
    /// A one-line row in a tool panel: a choice, a toggle, an action, a collapsible
    /// group's row, and a row of the Settings dialog, so that every one-line row is one
    /// height. `row` stays for text fields and segments, `menu_line` for popups' lines.
    pub panel_line: f32,
    /// A control's side outside a tool's rows: a section header's buttons, a segmented
    /// control, egui's own widgets; the bars' buttons are `bar_button`.
    pub control: f32,
    /// The height of a tool row's parts: the value field, the row's own buttons (Auto,
    /// the picker), the kept marker and a dropdown row's box.
    pub field: f32,
    /// The least side of a target in the Tools panel ([`Sizes::target_of`]): a row's end
    /// items, a choice's kept marker, a segmented choice's options, a slider's top line, a
    /// section header's buttons, the tab bar's » and ⋮ and a tool's own buttons, each no
    /// smaller: an icon keeps its size, a text button's plate grows to the target's height.
    /// None in Standard, 0; 44 in Touch mode (decision 94).
    pub target: f32,
    pub icon: f32,
    pub icon_large: f32,
    /// A section's header, whose title and buttons are centred in it; the whole height is
    /// the click target.
    pub section_header: f32,
    /// The width of a section header's buttons, each around an icon as wide: 14 points,
    /// a control high.
    pub section_button: f32,
    /// The slot at a section header's start, before its title (decision 115): this wide and
    /// the header high, the whole of it a rocker's target. 44 in Touch mode (decision 94).
    pub section_slot: f32,
    /// A tool's rocker, `rocker_width` × `rocker_height`, centred in the header's slot.
    pub rocker_width: f32,
    pub rocker_height: f32,
    /// The Toolbar's height with Toolbar Labels off; a theme file may still name it
    /// `top_bar` ([`OLD_SIZES`]).
    #[serde(alias = "top_bar")]
    pub toolbar: f32,
    /// The Toolbar's height with Toolbar Labels on, each word on its line under its icon
    /// (decision 92).
    pub toolbar_labelled: f32,
    /// A labelled Toolbar button's height, its icon and word, centred in the panel.
    pub toolbar_item: f32,
    /// The side of the Toolbar parts' buttons, », the spinner and the ☰ menu button, the
    /// save state's height, a [`ToolButton`](crate::components::ToolButton)'s and a sheet
    /// bar's folded Select ▾'s.
    pub toolbar_button: f32,
    /// The viewer bar's depth, the browser bar's across a column's top and its width at a
    /// row's start, and their icon buttons' side.
    pub bar: f32,
    pub bar_button: f32,
    /// A Linux caption button's side, its circle's diameter; Windows' are the panel's
    /// height and 46 points wide, as Windows 11's.
    pub caption_button: f32,
    /// The customise mode's Done button's height.
    pub toolbar_done: f32,
    /// A slider row's height, its padding included, and the strip the track runs in,
    /// under a top line a field high (`docs/gui.md`, How the rows are laid out).
    pub slider_row: f32,
    pub track_strip: f32,
    /// The marker beside a row's label, and a value field's width, the narrowest a
    /// dropdown row's box can be.
    pub marker_column: f32,
    pub value_column: f32,
    /// The slider's marker, the handle on its track and a curve's
    /// ([`Marker`](crate::components::Marker)), each shape before its outline: the
    /// triangle `marker_triangle_width` × `marker_triangle_height`, the circle
    /// `marker_circle` across, and the square `marker_square_width` ×
    /// `marker_square_height`, its corners rounded `marker_square_radius`. Not the kept
    /// marker beside the label, in `marker_column`.
    pub marker_triangle_width: f32,
    pub marker_triangle_height: f32,
    pub marker_circle: f32,
    pub marker_square_width: f32,
    pub marker_square_height: f32,
    pub marker_square_radius: f32,
    /// A graph widget's point ([`CurvePoint`](crate::components::CurvePoint)), its
    /// diameter before its outline; the line a graph draws through its points, its width;
    /// and the bar from a graph's ground to a point, its width, a slider's track's.
    pub curve_point: f32,
    pub curve_line: f32,
    pub curve_bar: f32,
    /// A switch's track, `switch_width` by `switch_height`, fully rounded, and its round
    /// knob, `switch_knob` across, centred in the end it sits at.
    pub switch_width: f32,
    pub switch_height: f32,
    pub switch_knob: f32,
    /// A row of the Settings dialog, its label at the start and its control in a column
    /// at the end (`docs/gui.md`, The Settings dialog).
    pub setting_row: f32,
    /// The height of every box in a settings row: a combo, a segmented well, a field, a
    /// slider's line, a number's box, a button.
    pub setting_control: f32,
    /// The width of a settings row's control column, which boxes and wells fill and at
    /// whose end a switch, a number and a button sit.
    pub setting_column: f32,
    /// A settings switch's track, `setting_switch_width` × `setting_switch_height`, and
    /// its knob, `setting_switch_knob` across: a tool's switch a size up.
    pub setting_switch_width: f32,
    pub setting_switch_height: f32,
    pub setting_switch_knob: f32,
    /// The cursors' well's track, each face and chevron `cursor_face_height` high in it
    /// (`docs/cursors.md`, The well).
    pub cursor_well: f32,
    /// A face's width beside its chevron, and a chevron's, right against it.
    pub cursor_face: f32,
    pub cursor_chevron: f32,
    /// The width of a face with no chevron: a group of one with no settings.
    pub cursor_face_alone: f32,
    /// A face's height and its chevron's, centred in the track.
    pub cursor_face_height: f32,
    /// The Tools panel's usual width; a theme file may still name it `side_panel`
    /// ([`OLD_SIZES`]).
    #[serde(alias = "side_panel")]
    pub tools_panel: f32,
    /// The narrowest the Tools panel's edge takes it, within the settings schema's widths:
    /// 240 points; 360 in Touch mode, so the caption's controls keep 44 beside the
    /// Browser's column (decision 94).
    pub tools_panel_least: f32,
    /// The most a list inside a section grows to outside the Tools panel's body, where its
    /// section stops at two thirds of the body's height instead: 240 points.
    pub section_list: f32,
    /// Learn's panel's width, under the Toolbar's Learn (decision 97): 600 points.
    pub learn_panel: f32,
    /// The grip a bottom sheet's handle draws, `grip_width` × `grip_height`, fully rounded,
    /// centred in the handle's strip ([`SheetHandle`](crate::components::SheetHandle)).
    pub grip_width: f32,
    pub grip_height: f32,
}

#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Shape {
    pub radius_small: f32,
    pub radius: f32,
    pub radius_large: f32,
    /// The corners of a menu and every list the popup service draws, a choice's included:
    /// one look for every drawn popup. Its chosen line uses `radius_large`.
    pub menu_radius: f32,
    /// The corners of a tooltip, About, and egui's own windows and menus.
    pub popup_radius: f32,
    pub hairline: f32,
    /// The ground left between a checkbox, a text button or an icon button and its focus
    /// ring, so the ring never touches the control, nor an amber one.
    pub focus_gap: f32,
    /// The focus ring's width: 1.5 points of `focus_ring`. The components' shared ring and
    /// the overlay's ring on the photo read it.
    pub focus_width: f32,
    /// The faint edge of a menu, drawn popup or tooltip: a half point, a full one in the
    /// high-contrast theme.
    pub popup_hairline: f32,
    /// The border between the window's panels (the Toolbar, the Tools panel, the viewer
    /// bar, the Browser), in `separator`'s colour: 2 points. Lines inside a panel stay
    /// `hairline`.
    pub separator_width: f32,
    /// A slider's track, and the moved part drawn on it.
    pub track: f32,
}

/// The on-photo overlay's sizes, in points, the same at every zoom (`docs/gui.md`, On-photo
/// overlays): darktable's picker drawing (`src/views/darkroom.c:331-470`), whose logical
/// pixels are points. The selected weight doubles the line and its halo.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct OverlaySizes {
    /// The line's white, 1 point (`darkroom.c:344`, `:441`).
    pub line: f32,
    /// The black under it, 3 points (`:437`), so a point of it shows on each side.
    pub halo: f32,
    /// The secondary weight's dash and the gap after it, 4 points each (`:345`).
    pub dash: f32,
    /// A square handle's side, 10 points (`:392`).
    pub handle: f32,
    /// The least half-pixel, 4 points (`:365`): the point marks' unit, a crosshair reaching
    /// 4 or 5 of them and a centre's radius one. Half a frame pixel, rounded, when larger.
    pub half_pixel: f32,
    /// A frame's handles, an angle at each corner and a bar on each edge
    /// ([`crate::overlay::Grip`]): their white 2 points over their black 6.
    pub grip: f32,
    pub grip_halo: f32,
    /// The handle dragged: its white 3 points, `overlay_held`, over its black 8.
    pub grip_held: f32,
    pub grip_held_halo: f32,
    /// How far a corner's angle reaches along each edge from the corner, and an edge's bar
    /// each way from the edge's middle, 12 points.
    pub grip_arm: f32,
    /// A square's side of a view's checkerboard (`colors.checkerboard_light`), 8 points,
    /// darktable's default size.
    pub checkerboard: f32,
    /// How opaque the composition guides are drawn, 0.6: their lines the overlay's
    /// secondary mark, quieter than the marks a person acts on so the photo shows through.
    pub guide_opacity: f32,
    /// The level grid's cell, a square 38 points a side, the same at every zoom and photo
    /// size ([`crate::level_grid`]).
    pub level_grid_pitch: f32,
    /// The level grid's white line, 0.6 points, thinner than a mark's, over its black
    /// `level_grid_halo`, 1.8 points, so it reads on a dark photo too.
    pub level_grid_line: f32,
    pub level_grid_halo: f32,
}

/// A section header's tooltip's own sizes, in points (`docs/gui.md`, The header's
/// tooltip): its width and where it goes, its padding, the gaps between its parts, its
/// tag, its photo and its link. Its other sizes are the scale's: 8 points from the panel
/// (`spacing.m`), 4 under the header inside it (`spacing.xs`).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AboutSizes {
    /// How wide it is beside the Tools panel: its photo and the padding at each side, 260.
    pub width: f32,
    /// The room beside the panel under which it goes inside the panel: its width and the
    /// 8 points from the panel, 268.
    pub room: f32,
    /// Inside the panel, how far in from each side it hangs, and under the header: 4.
    pub inside: f32,
    /// Its padding at its sides, 10, its top, 8, and its foot, 9.
    pub padding_x: f32,
    pub padding_top: f32,
    pub padding_bottom: f32,
    /// The line height of its words, 17, and of the name, 18.
    pub line: f32,
    pub name_line: f32,
    /// What it does 3 under the name; the photo 8 under that; when to reach for it 7 under
    /// the photo, and 3 under what it does where it has no photo; the hairline 8 under that.
    pub what_gap: f32,
    pub photo_gap: f32,
    pub when_gap: f32,
    pub link_gap: f32,
    /// Under the hairline, 7, and the hairline's own width, 0.5.
    pub link_top: f32,
    pub rule: f32,
    /// The link's icon, 12, and the gap after it, 5.
    pub link_icon: f32,
    pub link_icon_gap: f32,
    /// The tag's height, 18, its corner, 9, and its padding at its sides, 7.
    pub tag_height: f32,
    pub tag_radius: f32,
    pub tag_padding_x: f32,
    /// The photo's width and height, 240 and 160, and its corners, 4.
    pub photo_width: f32,
    pub photo_height: f32,
    pub photo_radius: f32,
    /// The labels on the photo, Before and After: the type's size, 10, its line, 14, the
    /// padding at their sides, 5, their corners, 3, and their distance from the photo's
    /// edges, 5.
    pub label_text: f32,
    pub label_line: f32,
    pub label_padding_x: f32,
    pub label_radius: f32,
    pub label_inset: f32,
    /// The round badge of a photo that is turned: its size, 26, its icon, 16, and its
    /// distance from the photo's top right corner, 6.
    pub badge: f32,
    pub badge_icon: f32,
    pub badge_inset: f32,
}

/// The shadow beneath menus, drawn popups and tooltips, in points.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Elevation {
    pub shadow_offset: [i8; 2],
    pub shadow_blur: u8,
    pub shadow_spread: u8,
}

/// Durations in milliseconds; zero when motion is reduced.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Motion {
    pub hover_ms: f32,
    pub open_ms: f32,
    /// The Toolbar's wiggle as its customise mode starts (decision 92).
    pub wiggle_ms: f32,
}

#[derive(Debug, thiserror::Error)]
pub enum ThemeError {
    #[error("the theme file is not valid TOML or misses a token: {0}")]
    Toml(#[from] toml::de::Error),
    #[error(
        "the theme extends \"{0}\", which is not a built-in theme (dark, grey, light, high-contrast)"
    )]
    UnknownBase(String),
    #[error("`extends` must name a built-in theme, as text")]
    BadExtends,
    /// A rule of the accent's family, or a rule where a colour belongs, that cannot be
    /// read: `token` is its place, as `colors.accent_hover`.
    #[error("{token}: {reason}")]
    Accent { token: String, reason: String },
}

/// Something a theme's check found.
#[derive(Clone, Debug, PartialEq)]
pub enum Issue {
    /// A token against its background falls short of the contrast its use needs.
    Contrast {
        token: &'static str,
        against: &'static str,
        ratio: f32,
        minimum: f32,
    },
    /// A token is the very colour of the background it marks something on.
    Unseen {
        token: &'static str,
        against: &'static str,
    },
    /// A token is nearer a colour than it may be, so the two read as one: `accent_text`, which
    /// marks a chosen tab or a toggle that is on, beside the neutral text colours.
    Alike {
        token: &'static str,
        against: &'static str,
        distance: f32,
        minimum: f32,
    },
    /// A neutral token, the photo's surround or a hover border, has a tint or is transparent.
    NotNeutral { token: &'static str },
    /// A size smaller than the parts it holds, which would then spill out of it.
    TooSmall {
        token: &'static str,
        size: f32,
        parts: &'static str,
        minimum: f32,
    },
}

impl fmt::Display for Issue {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Issue::Contrast {
                token,
                against,
                ratio,
                minimum,
            } => write!(
                f,
                "{token} on {against} has a contrast of {ratio:.1}:1, below {minimum}:1"
            ),
            Issue::Unseen { token, against } => {
                write!(
                    f,
                    "{token} is the same colour as {against}, so it cannot be seen"
                )
            }
            Issue::Alike {
                token,
                against,
                distance,
                minimum,
            } => write!(
                f,
                "{token} is only {distance:.2} from {against} in OKLab, less than {minimum}, so the two read as one"
            ),
            Issue::NotNeutral { token } => {
                write!(f, "{token} must be an opaque neutral grey")
            }
            Issue::TooSmall {
                token,
                size,
                parts,
                minimum,
            } => write!(
                f,
                "{token} is {size} points, less than {parts} ({minimum} points), which it holds"
            ),
        }
    }
}

/// WCAG AA: body text, and large text and the parts of controls.
const TEXT: f32 = 4.5;
const CONTROL: f32 = 3.0;
/// WCAG AAA for body text, which the high-contrast theme promises.
const TEXT_AAA: f32 = 7.0;
/// The chosen line's band apart from the band under the pointer, as History's end beside
/// the line pointed at, and from the grounds a list is drawn on, the panel and, as
/// Settings' pages, `sunken`; and the accent's bands, `selection` and `accent_subtle`, from
/// the grounds they are drawn on.
const BANDS: f32 = 1.08;
/// How far `accent_text` keeps from each neutral text colour, `text_secondary`, `text` and
/// `text_strong`, as a straight distance in OKLab: the built-in themes' own accents are
/// 0.09 (grey's) or more from them, so none of them moves. Contrast cannot tell them apart,
/// as the dark theme's amber and its `text_secondary` are of one luminance.
const TEXT_APART: f32 = 0.08;
/// How strongly a header's peek band, `accent_subtle`, is drawn over the panel.
pub(crate) const PEEK: f32 = 0.6;

/// The sizes named after the window's parts' old names, which a theme file may still say,
/// and their names now (decision 95).
pub const OLD_SIZES: [(&str, &str); 2] = [("top_bar", "toolbar"), ("side_panel", "tools_panel")];

/// Names each of a theme file's sizes still under its old name ([`OLD_SIZES`]) as it is
/// named now, so an override of a built-in theme's replaces its value rather than standing
/// beside it. A file that says both keeps both, which reading refuses as a duplicate field.
fn new_sizes(table: &mut toml::Table) {
    let Some(sizes) = table.get_mut("sizes").and_then(toml::Value::as_table_mut) else {
        return;
    };
    for (old, new) in OLD_SIZES {
        if !sizes.contains_key(new)
            && let Some(value) = sizes.remove(old)
        {
            sizes.insert(new.to_owned(), value);
        }
    }
}

impl Theme {
    /// A built-in theme. They are compiled in and tested, so this cannot fail.
    pub fn builtin(which: Builtin) -> Theme {
        let table = which
            .source()
            .parse()
            .expect("the built-in themes parse; tested");
        Theme::from_table(table, Some(which)).expect("the built-in themes read; tested")
    }

    /// Reads a theme file: a full theme, or one that `extends` a built-in theme and
    /// overrides some of its tokens.
    pub fn from_toml(text: &str) -> Result<Theme, ThemeError> {
        let mut table: toml::Table = text.parse()?;
        new_sizes(&mut table);
        let Some(base) = table.remove("extends") else {
            return Theme::from_table(table, None);
        };
        let base = base.as_str().ok_or(ThemeError::BadExtends)?;
        let builtin =
            Builtin::from_id(base).ok_or_else(|| ThemeError::UnknownBase(base.to_owned()))?;
        let mut merged: toml::Table = builtin.source().parse()?;
        merge(&mut merged, table);
        Theme::from_table(merged, Some(builtin))
    }

    /// A theme from its table, merged with the one it extends: the accent's family's rules
    /// taken out, the tokens read, then the family made from the theme's own accent.
    fn from_table(mut table: toml::Table, base: Option<Builtin>) -> Result<Theme, ThemeError> {
        let family = accent::Family::take(&mut table)?;
        let theme: Theme = table.try_into()?;
        Ok(Theme {
            base,
            family: family.authored(&theme.colors),
            ..theme
        }
        .with_accent(None))
    }

    /// Whether this is the high-contrast theme or one extending it.
    fn high_contrast(&self) -> bool {
        self.base == Some(Builtin::HighContrast)
    }

    /// The contrast text holds on its grounds: AAA's in the high-contrast theme and any theme
    /// extending it, which it promises, AA's in the rest.
    fn text_ratio(&self) -> f32 {
        if self.high_contrast() { TEXT_AAA } else { TEXT }
    }

    /// Checks the theme for readable text and controls, for a menu's chosen line that
    /// shows, for a neutral surround, and for a slider row tall enough for its parts.
    #[expect(
        clippy::too_many_lines,
        reason = "one check per rule a theme holds to, in order"
    )]
    pub fn check(&self) -> Vec<Issue> {
        let c = &self.colors;
        let pairs = [
            ("text", c.text, "panel", c.panel, TEXT),
            ("text", c.text, "dialog_header", c.dialog_header, TEXT),
            // The frame strip's title, on the header's colour on Windows and Linux.
            (
                "text_strong",
                c.text_strong,
                "dialog_header",
                c.dialog_header,
                TEXT,
            ),
            ("text", c.text, "surface", c.surface, TEXT),
            ("text", c.text, "raised", c.raised, TEXT),
            ("text", c.text, "sunken", c.sunken, TEXT),
            ("text", c.text, "field_selection", c.field_selection, TEXT),
            ("text_strong", c.text_strong, "surface", c.surface, TEXT),
            // The chosen line's lesser words, as History's end says what it changed.
            ("text", c.text, "list_chosen", c.list_chosen, TEXT),
            ("list_chosen", c.list_chosen, "hover", c.hover, BANDS),
            ("list_chosen", c.list_chosen, "panel", c.panel, BANDS),
            ("list_chosen", c.list_chosen, "sunken", c.sunken, BANDS),
            (
                "text_strong",
                c.text_strong,
                "list_chosen",
                c.list_chosen,
                TEXT,
            ),
            ("text_secondary", c.text_secondary, "panel", c.panel, TEXT),
            (
                "text_secondary",
                c.text_secondary,
                "dialog_header",
                c.dialog_header,
                TEXT,
            ),
            ("text_secondary", c.text_secondary, "raised", c.raised, TEXT),
            // A row's lesser words under the pointer, and on the chosen line of a list.
            ("text_secondary", c.text_secondary, "hover", c.hover, TEXT),
            (
                "text_secondary",
                c.text_secondary,
                "list_chosen",
                c.list_chosen,
                TEXT,
            ),
            (
                "surround_text",
                c.text_on_surround(),
                "photo_surround",
                c.photo_surround,
                TEXT,
            ),
            (
                "surround_text_secondary",
                c.surround_text_secondary,
                "photo_surround",
                c.photo_surround,
                CONTROL,
            ),
            // The Tools panel's chosen tab, its icon and name on its `panel` plate.
            ("accent_text", c.accent_text, "panel", c.panel, TEXT),
            // An icon toggle that is on (decision 81) on the Toolbar and the bars.
            ("accent_text", c.accent_text, "surface", c.surface, TEXT),
            // The cursors' well: the chosen cursor's icon on its track; and a scope's toggle
            // that is on, on its plate.
            ("accent_text", c.accent_text, "sunken", c.sunken, TEXT),
            // Settings' page shown, its icon and name on its `raised` plate.
            ("accent_text", c.accent_text, "raised", c.raised, TEXT),
            ("text_on_accent", c.text_on_accent, "accent", c.accent, TEXT),
            (
                "text_on_accent",
                c.text_on_accent,
                "accent_hover",
                c.accent_hover,
                TEXT,
            ),
            (
                "text_on_accent",
                c.text_on_accent,
                "accent_pressed",
                c.accent_pressed,
                TEXT,
            ),
            // A button's words on its plate in each state.
            ("text", c.text, "button", c.button, TEXT),
            (
                "text_on_button_hover",
                c.text_on_button_hover,
                "button_hover",
                c.button_hover,
                TEXT,
            ),
            ("text", c.text, "button_pressed", c.button_pressed, TEXT),
            // A switch's knob on its track, on (`docs/gui.md`, Switches and boolean rows).
            ("text_strong", c.text_strong, "button", c.button, CONTROL),
            (
                "text_strong",
                c.text_strong,
                "button_hover",
                c.button_hover,
                CONTROL,
            ),
            // The Settings dialog's controls (`docs/gui.md`, The Settings dialog): a
            // combo's option on `raised`; a chosen segment and an on chip on `button`, as a
            // bar's chosen segment is; a field's text, a number's unit, an off segment and an
            // off chip in their `sunken` wells; a row's label and its changed mark under the
            // pointer's band; a slider's thumb on its track; a number out of range outlined
            // on its well.
            ("text_strong", c.text_strong, "raised", c.raised, TEXT),
            ("text_strong", c.text_strong, "button", c.button, TEXT),
            ("text_strong", c.text_strong, "sunken", c.sunken, TEXT),
            ("text_secondary", c.text_secondary, "sunken", c.sunken, TEXT),
            ("text", c.text, "hover", c.hover, TEXT),
            ("kept_marker", c.kept_marker, "hover", c.hover, CONTROL),
            (
                "text_secondary",
                c.text_secondary,
                "sunken_deep",
                c.sunken_deep(),
                CONTROL,
            ),
            ("error", c.error, "sunken", c.sunken, CONTROL),
            // A ticked box is a control's part on every ground it is drawn on, and so is
            // its tick on it in each state, a disabled one's included.
            ("check", c.check, "panel", c.panel, CONTROL),
            ("check", c.check, "raised", c.raised, CONTROL),
            ("check", c.check, "sunken", c.sunken, CONTROL),
            ("check_pressed", c.check_pressed, "panel", c.panel, CONTROL),
            ("check_mark", c.check_mark, "check", c.check, CONTROL),
            (
                "check_mark",
                c.check_mark,
                "check_hover",
                c.check_hover,
                CONTROL,
            ),
            (
                "check_mark",
                c.check_mark,
                "check_pressed",
                c.check_pressed,
                CONTROL,
            ),
            (
                "check_mark",
                c.check_mark,
                "text_disabled",
                c.text_disabled,
                CONTROL,
            ),
            ("channel_red", c.channel_red, "surface", c.surface, TEXT),
            ("channel_green", c.channel_green, "surface", c.surface, TEXT),
            ("channel_blue", c.channel_blue, "surface", c.surface, TEXT),
            ("warning", c.warning, "panel", c.panel, TEXT),
            ("error", c.error, "panel", c.panel, TEXT),
            ("success", c.success, "panel", c.panel, TEXT),
            ("focus_ring", c.focus_ring, "panel", c.panel, CONTROL),
            // The frame strip's close button focused, its ring with no fill, on Windows and
            // Linux.
            (
                "focus_ring",
                c.focus_ring,
                "dialog_header",
                c.dialog_header,
                CONTROL,
            ),
            (
                "text_on_close_hover",
                c.text_on_close_hover,
                "close_hover",
                c.close_hover,
                CONTROL,
            ),
            // Linux's caption buttons: the glyph at rest on the Toolbar, then on its circle.
            (
                "text_secondary",
                c.text_secondary,
                "surface",
                c.surface,
                CONTROL,
            ),
            (
                "text",
                c.text,
                "caption_plate_hover",
                c.caption_plate_hover,
                CONTROL,
            ),
            (
                "text",
                c.text,
                "caption_plate_pressed",
                c.caption_plate_pressed,
                CONTROL,
            ),
            ("slider_handle", c.slider_handle, "panel", c.panel, CONTROL),
            (
                "slider_handle_hover",
                c.slider_handle_hover,
                "panel",
                c.panel,
                CONTROL,
            ),
            (
                "slider_handle_active",
                c.slider_handle_active,
                "panel",
                c.panel,
                CONTROL,
            ),
            ("kept_marker", c.kept_marker, "panel", c.panel, CONTROL),
            (
                "control_outline",
                c.control_outline,
                "panel",
                c.panel,
                CONTROL,
            ),
            (
                "control_outline",
                c.control_outline,
                "sunken",
                c.sunken,
                CONTROL,
            ),
            // A text input's border under the pointer, on its well at rest and lit.
            (
                "input_hover_border",
                c.input_hover_border,
                "sunken",
                c.sunken,
                CONTROL,
            ),
            (
                "input_hover_border",
                c.input_hover_border,
                "sunken_hover",
                c.sunken_hover,
                CONTROL,
            ),
            // A tool's rocker while the tool is off, its paddle's outer end, flush with its
            // track's, and high contrast's outline on the header (decision 115).
            ("rocker", c.rocker, "panel", c.panel, CONTROL),
            // Its lines on its plate, under the pointer and pressed, in `text_secondary`.
            (
                "text_secondary",
                c.text_secondary,
                "button",
                c.button,
                CONTROL,
            ),
            (
                "text_secondary",
                c.text_secondary,
                "button_pressed",
                c.button_pressed,
                CONTROL,
            ),
            ("frame_ring", c.frame_ring, "surface", c.surface, CONTROL),
            // A header tooltip's tags: their text on each tint, the one that runs from
            // Captured light to Final tones on both of its ends.
            (
                "about_tag_raw_text",
                c.about_tag_raw_text,
                "about_tag_raw",
                c.about_tag_raw,
                self.text_ratio(),
            ),
            (
                "about_tag_scene_text",
                c.about_tag_scene_text,
                "about_tag_scene",
                c.about_tag_scene,
                self.text_ratio(),
            ),
            (
                "about_tag_display_text",
                c.about_tag_display_text,
                "about_tag_display",
                c.about_tag_display,
                self.text_ratio(),
            ),
            (
                "about_tag_scene_to_display_text",
                c.about_tag_scene_to_display_text,
                "about_tag_scene",
                c.about_tag_scene,
                self.text_ratio(),
            ),
            (
                "about_tag_scene_to_display_text",
                c.about_tag_scene_to_display_text,
                "about_tag_display",
                c.about_tag_display,
                self.text_ratio(),
            ),
            ("label_red", c.label_red, "surface", c.surface, CONTROL),
            (
                "label_yellow",
                c.label_yellow,
                "surface",
                c.surface,
                CONTROL,
            ),
            ("label_green", c.label_green, "surface", c.surface, CONTROL),
            ("label_blue", c.label_blue, "surface", c.surface, CONTROL),
            (
                "label_purple",
                c.label_purple,
                "surface",
                c.surface,
                CONTROL,
            ),
            // The thumb at rest is quieter than a control, on purpose; once the pointer is
            // on it, it reads as one.
            (
                "scroll_thumb_hover",
                c.scroll_thumb_hover,
                "sunken",
                c.sunken,
                CONTROL,
            ),
            (
                "scroll_thumb_active",
                c.scroll_thumb_active,
                "sunken",
                c.sunken,
                CONTROL,
            ),
        ];
        // The accent's bands, held to what draws them (`accent::Band`).
        let pairs = pairs.into_iter().chain(accent::band_checks(c));
        // A menu's chosen line: a band that shows on `raised`, its text readable on it. The
        // high-contrast theme, and any theme extending it, holds the band to a control's
        // part's ratio, its text to AAA's and a disabled line to a control's.
        let high_contrast = self.high_contrast();
        let mut menu_band = vec![(
            "text_on_menu_hover",
            c.text_on_menu_hover,
            "menu_hover",
            c.menu_hover,
            self.text_ratio(),
        )];
        if high_contrast {
            menu_band.push((
                "text_disabled",
                c.text_disabled,
                "menu_hover",
                c.menu_hover,
                CONTROL,
            ));
        }
        // A plate's edge, where the theme draws one, carries the plate on the grounds it
        // sits on: the high-contrast theme's, where plate and ground are both black. So does
        // a disabled plate's, drawn in `text_disabled`.
        if c.button_edge.a() > 0 {
            menu_band.extend([
                ("button_edge", c.button_edge, "panel", c.panel, CONTROL),
                ("button_edge", c.button_edge, "raised", c.raised, CONTROL),
                ("text_disabled", c.text_disabled, "panel", c.panel, CONTROL),
            ]);
        }
        // So does the circle of Linux's caption buttons in high contrast, drawn with no
        // edge of its own.
        if high_contrast {
            menu_band.extend([
                (
                    "caption_plate_hover",
                    c.caption_plate_hover,
                    "surface",
                    c.surface,
                    CONTROL,
                ),
                (
                    "caption_plate_pressed",
                    c.caption_plate_pressed,
                    "surface",
                    c.surface,
                    CONTROL,
                ),
            ]);
        }
        // A tool's rocker's paddle on its track in each state (decision 115): Off at rest,
        // under the pointer, held down and disabled; On's at rest and under the pointer,
        // `text` on `button` and `text_strong` on `button_hover`, are held above. Where
        // plates have an edge, every paddle on `rocker_ground`, its outline round it.
        if c.button_edge.a() > 0 {
            menu_band.extend(
                [
                    ("text", c.text),
                    ("rocker", c.rocker),
                    ("text_strong", c.text_strong),
                    ("accent_text", c.accent_text),
                    ("text_disabled", c.text_disabled),
                ]
                .map(|(token, paddle)| (token, paddle, "rocker_ground", c.rocker_ground, CONTROL)),
            );
        } else {
            menu_band.extend([
                ("rocker", c.rocker, "sunken", c.sunken, CONTROL),
                (
                    "text_strong",
                    c.text_strong,
                    "sunken_hover",
                    c.sunken_hover,
                    CONTROL,
                ),
                (
                    "accent_text",
                    c.accent_text,
                    "button_pressed",
                    c.button_pressed,
                    CONTROL,
                ),
                (
                    "text_disabled",
                    c.text_disabled,
                    "sunken",
                    c.sunken,
                    CONTROL,
                ),
            ]);
        }
        let mut issues = Vec::new();
        // The marks drawn in `accent_text` against the neutral marks beside them.
        issues.extend(accent::text_distances(c).into_iter().filter_map(
            |(token, against, distance)| {
                (distance < TEXT_APART).then_some(Issue::Alike {
                    token,
                    against,
                    distance,
                    minimum: TEXT_APART,
                })
            },
        ));
        if c.menu_hover == c.raised {
            issues.push(Issue::Unseen {
                token: "menu_hover",
                against: "raised",
            });
        } else if high_contrast {
            menu_band.push(("menu_hover", c.menu_hover, "raised", c.raised, CONTROL));
        }
        issues.extend(pairs.into_iter().chain(menu_band).filter_map(
            |(token, fg, against, bg, minimum)| {
                let minimum = if minimum == TEXT
                    && matches!(
                        token,
                        "text" | "text_strong" | "text_secondary" | "accent_text"
                    ) {
                    self.text_ratio()
                } else {
                    minimum
                };
                let ratio = contrast(bg.blend(fg), bg);
                (ratio < minimum).then_some(Issue::Contrast {
                    token,
                    against,
                    ratio,
                    minimum,
                })
            },
        ));
        // The caption reads on every background the user can choose, its text and its
        // lesser marks as `with_background` sets them there.
        for &(background, id) in Background::OPTIONS {
            let grey = background.grey();
            let on = self.clone().with_background(Some(background)).colors;
            for (token, colour, minimum) in [
                ("surround_text", on.text_on_surround(), TEXT),
                (
                    "surround_text_secondary",
                    on.surround_text_secondary,
                    CONTROL,
                ),
            ] {
                let ratio = contrast(grey.blend(colour), grey);
                if ratio < minimum {
                    issues.push(Issue::Contrast {
                        token,
                        against: id,
                        ratio,
                        minimum,
                    });
                }
            }
        }
        for (token, colour) in [
            ("photo_surround", c.photo_surround),
            ("input_hover_border", c.input_hover_border),
        ] {
            let [r, g, b, a] = colour.to_srgba_unmultiplied();
            if r != g || g != b || a != 255 {
                issues.push(Issue::NotNeutral { token });
            }
        }
        // The slider row is built upwards from its bottom: its padding under the track, the
        // track's strip, then the top line, a field high and at least a target. What is left
        // is its padding above, which a shorter row would make negative, pushing the top
        // line out of it.
        let s = &self.sizes;
        let minimum = s.target_of(s.field) + s.track_strip + self.spacing.xxs;
        if s.slider_row < minimum {
            issues.push(Issue::TooSmall {
                token: "sizes.slider_row",
                size: s.slider_row,
                parts: "sizes.field (sizes.target where larger) + sizes.track_strip + spacing.xxs",
                minimum,
            });
        }
        issues
    }

    /// The colour tokens with their names, for the gallery.
    pub fn named_colors(&self) -> Vec<(&'static str, Color32)> {
        let c = &self.colors;
        vec![
            ("surface", c.surface),
            ("panel", c.panel),
            ("dialog_header", c.dialog_header),
            ("raised", c.raised),
            ("scrim", c.scrim),
            ("sunken", c.sunken),
            ("sunken_hover", c.sunken_hover),
            ("input_hover_border", c.input_hover_border),
            ("photo_surround", c.photo_surround),
            ("surround_text", c.surround_text),
            ("surround_text_on_light", c.surround_text_on_light),
            ("surround_text_secondary", c.surround_text_secondary),
            ("text", c.text),
            ("text_strong", c.text_strong),
            ("text_secondary", c.text_secondary),
            ("text_disabled", c.text_disabled),
            ("text_on_accent", c.text_on_accent),
            ("border", c.border),
            ("menu_edge", c.menu_edge),
            ("menu_shadow", c.menu_shadow),
            ("control_outline", c.control_outline),
            ("button", c.button),
            ("button_hover", c.button_hover),
            ("text_on_button_hover", c.text_on_button_hover),
            ("button_pressed", c.button_pressed),
            ("button_edge", c.button_edge),
            ("check", c.check),
            ("check_hover", c.check_hover),
            ("check_pressed", c.check_pressed),
            ("check_mark", c.check_mark),
            ("rocker", c.rocker),
            ("rocker_ground", c.rocker_ground),
            ("rocker_mark", c.rocker_mark),
            ("divider", c.divider),
            ("separator", c.separator),
            ("accent", c.accent),
            ("accent_hover", c.accent_hover),
            ("accent_pressed", c.accent_pressed),
            ("accent_text", c.accent_text),
            ("accent_subtle", c.accent_subtle),
            ("focus_ring", c.focus_ring),
            ("selection", c.selection),
            ("field_selection", c.field_selection),
            ("hover", c.hover),
            ("menu_hover", c.menu_hover),
            ("text_on_menu_hover", c.text_on_menu_hover),
            ("list_chosen", c.list_chosen),
            ("close_hover", c.close_hover),
            ("text_on_close_hover", c.text_on_close_hover),
            ("caption_plate_hover", c.caption_plate_hover),
            ("caption_plate_pressed", c.caption_plate_pressed),
            ("slider_track", c.slider_track),
            ("slider_fill", c.slider_fill),
            ("slider_handle", c.slider_handle),
            ("slider_handle_outline", c.slider_handle_outline),
            ("slider_handle_hover", c.slider_handle_hover),
            ("slider_handle_active", c.slider_handle_active),
            ("kept_marker", c.kept_marker),
            ("scroll_thumb", c.scroll_thumb),
            ("scroll_thumb_hover", c.scroll_thumb_hover),
            ("scroll_thumb_active", c.scroll_thumb_active),
            ("channel_red", c.channel_red),
            ("channel_green", c.channel_green),
            ("channel_blue", c.channel_blue),
            ("graph_histogram", c.graph_histogram),
            ("warning", c.warning),
            ("error", c.error),
            ("success", c.success),
            ("clip_shadows", c.clip_shadows),
            ("clip_highlights", c.clip_highlights),
            ("clip_gamut", c.clip_gamut),
            ("mask_overlay", c.mask_overlay),
            ("checkerboard_light", c.checkerboard_light),
            ("checkerboard_dark", c.checkerboard_dark),
            ("overlay_line", c.overlay_line),
            ("overlay_halo", c.overlay_halo),
            ("overlay_dim", c.overlay_dim),
            ("overlay_held", c.overlay_held),
            ("overlay_plate", c.overlay_plate),
            ("overlay_text", c.overlay_text),
            ("overlay_text_secondary", c.overlay_text_secondary),
            ("frame_ring", c.frame_ring),
            ("thumb_scrim", c.thumb_scrim),
            ("text_on_thumb_scrim", c.text_on_thumb_scrim),
            ("warning_on_thumb_scrim", c.warning_on_thumb_scrim),
            ("about_rule", c.about_rule),
            ("about_tag_raw", c.about_tag_raw),
            ("about_tag_raw_text", c.about_tag_raw_text),
            ("about_tag_scene", c.about_tag_scene),
            ("about_tag_scene_text", c.about_tag_scene_text),
            ("about_tag_display", c.about_tag_display),
            ("about_tag_display_text", c.about_tag_display_text),
            (
                "about_tag_scene_to_display_text",
                c.about_tag_scene_to_display_text,
            ),
            ("about_photo_label", c.about_photo_label),
            ("about_photo_label_text", c.about_photo_label_text),
            ("label_red", c.label_red),
            ("label_yellow", c.label_yellow),
            ("label_green", c.label_green),
            ("label_blue", c.label_blue),
            ("label_purple", c.label_purple),
        ]
    }

    /// Writes the theme into egui's styles, for the egui widgets used directly (text
    /// fields, scroll bars, menus). Fonts are set apart ([`crate::fonts`]).
    fn apply(&self, style: &mut egui::Style) {
        let c = &self.colors;
        let mut v = if self.dark {
            egui::Visuals::dark()
        } else {
            egui::Visuals::light()
        };
        let hairline = |color| Stroke::new(self.shape.hairline, color);

        v.panel_fill = c.panel;
        v.window_fill = c.raised;
        v.window_stroke = Stroke::new(self.shape.popup_hairline, c.menu_edge);
        v.window_corner_radius = radius(self.shape.popup_radius);
        v.menu_corner_radius = radius(self.shape.popup_radius);
        let shadow = egui::Shadow {
            offset: self.elevation.shadow_offset,
            blur: self.elevation.shadow_blur,
            spread: self.elevation.shadow_spread,
            color: c.menu_shadow,
        };
        v.window_shadow = shadow;
        v.popup_shadow = shadow;
        v.faint_bg_color = c.surface;
        v.extreme_bg_color = c.sunken;
        v.text_edit_bg_color = Some(c.sunken);
        // Code's plain rectangle, without egui's rounded corners and margins.
        v.code = egui::CodeVisuals {
            bg_color: c.sunken,
            stroke: Stroke::NONE,
            text_color: None,
            corner_radius: CornerRadius::ZERO,
            margin: egui::Margin::ZERO,
        };
        v.hyperlink_color = c.accent_text;
        v.warn_fg_color = c.warning;
        v.error_fg_color = c.error;
        v.selection.bg_fill = c.selection;
        v.selection.stroke = Stroke::new(1.0, c.text);
        v.text_cursor.stroke = Stroke::new(2.0, c.accent_text);

        // egui's own widgets that are left, its selectable chips and frameless lines, take
        // the design system's plate: `button` at rest, a step up under the pointer, a step
        // back while pressed. Only the pressed one is a plate drawn whatever the widget, so
        // only it takes the edge where the theme edges plates: a chip or a line at rest or
        // under the pointer has none. egui shows a focused widget as active, so those few
        // show focus as pressed; the design system's own controls draw a ring instead
        // (`components::Button`).
        let w = &mut v.widgets;
        for (state, fill, border, text) in [
            (&mut w.noninteractive, c.panel, c.divider, c.text),
            (&mut w.inactive, c.button, Color32::TRANSPARENT, c.text),
            (
                &mut w.hovered,
                c.button_hover,
                Color32::TRANSPARENT,
                c.text_on_button_hover,
            ),
            (&mut w.active, c.button_pressed, c.button_edge, c.text),
            (&mut w.open, c.raised, c.border, c.text),
        ] {
            state.bg_fill = fill;
            state.weak_bg_fill = fill;
            state.bg_stroke = hairline(border);
            state.fg_stroke = Stroke::new(1.0, text);
            state.corner_radius = radius(self.shape.radius);
        }
        style.visuals = v;

        style.spacing.item_spacing = vec2(self.spacing.m, self.spacing.xs);
        style.spacing.interact_size.y = self.sizes.control;
        // Solid scroll bars, always shown where content scrolls, as the wireframe draws them.
        style.spacing.scroll = egui::style::ScrollStyle::solid();
        style.spacing.scroll.bar_width = 8.0;
        style.animation_time = self.motion.open_ms / 1000.0;
        for (text_style, size) in [
            (TextStyle::Small, self.text.small),
            (TextStyle::Body, self.text.body),
            (TextStyle::Button, self.text.body),
            (TextStyle::Monospace, self.text.body),
            (TextStyle::Heading, self.text.heading),
        ] {
            if let Some(font) = style.text_styles.get_mut(&text_style) {
                font.size = size;
            }
        }
    }
}

impl Default for Theme {
    fn default() -> Self {
        Theme::builtin(Builtin::default())
    }
}

/// Makes `theme` current, in the mode in use ([`Theme::in_mode`]) and with its type tokens
/// at the Font size [`set_font_sizes`] gave, if any: written into egui's styles and stored
/// for components, which read it with [`theme`]. Switching takes effect on the next frame,
/// with no restart.
pub fn set_theme(ctx: &egui::Context, theme: Theme) {
    ctx.data_mut(|data| data.insert_temp(chosen_id(), Arc::new(theme)));
    show(ctx);
}

/// Makes the theme chosen last, the default one before any, current in the mode in use and
/// at the Font size given, if any, its heights holding its type
/// ([`Theme::holding_its_type`]): as [`set_theme`], [`set_mode`](crate::set_mode) or
/// [`set_font_sizes`] changes one of them.
pub(crate) fn show(ctx: &egui::Context) {
    let theme = chosen_theme(ctx).in_mode(crate::mode(ctx));
    let theme = match font_sizes(ctx) {
        Some(sizes) => theme.following(&sizes),
        None => theme,
    }
    .holding_its_type();
    ctx.all_styles_mut(|style| theme.apply(style));
    ctx.data_mut(|data| data.insert_temp(theme_id(), Arc::new(theme)));
}

/// The current theme, in the mode in use; the default one until [`set_theme`] is called.
pub fn theme(ctx: &egui::Context) -> Arc<Theme> {
    ctx.data(|data| data.get_temp::<Arc<Theme>>(theme_id()))
        .unwrap_or_else(|| Arc::new(Theme::default()))
}

/// Makes the type tokens follow Android's Font size, `sizes` (decisions 94 and 122), or
/// none, as on the desktop, keep their own sizes: the theme [`set_theme`] last made current
/// is shown again with them, at once. The same sizes again change nothing.
pub fn set_font_sizes(ctx: &egui::Context, sizes: Option<FontSizes>) {
    if font_sizes(ctx).as_deref() == sizes.as_ref() {
        return;
    }
    ctx.data_mut(|data| match sizes {
        Some(sizes) => {
            data.insert_temp(font_sizes_id(), Arc::new(sizes));
        }
        None => data.remove::<Arc<FontSizes>>(font_sizes_id()),
    });
    show(ctx);
}

/// The Font size the type tokens follow, if any ([`set_font_sizes`]).
fn font_sizes(ctx: &egui::Context) -> Option<Arc<FontSizes>> {
    ctx.data(|data| data.get_temp::<Arc<FontSizes>>(font_sizes_id()))
}

/// The theme [`set_theme`] was given last, whatever the mode and the Font size, the default
/// one before any: what another context copies to look the same, setting its own mode
/// beside it.
pub fn chosen_theme(ctx: &egui::Context) -> Arc<Theme> {
    ctx.data(|data| data.get_temp::<Arc<Theme>>(chosen_id()))
        .unwrap_or_default()
}

fn theme_id() -> Id {
    Id::unique("apertrust-ui theme")
}

/// The theme as [`set_theme`] was given it, whatever the mode and the Font size.
fn chosen_id() -> Id {
    Id::unique("apertrust-ui chosen theme")
}

fn font_sizes_id() -> Id {
    Id::unique("apertrust-ui font sizes")
}

/// Touch mode's sizes (decision 94, `docs/gui.md`, Touch mode's sizes): a `[sizes]` table
/// of those it changes, whatever the theme.
const TOUCH: &str = include_str!("../../../data/themes/touch.toml");

impl Theme {
    /// This theme in `mode`: as it is in Standard; in Touch, with Touch mode's sizes
    /// (`data/themes/touch.toml`) in place of its own. Its colours, type and spacing stay.
    pub fn in_mode(&self, mode: Mode) -> Theme {
        match mode {
            Mode::Standard => self.clone(),
            Mode::Touch => Theme {
                sizes: self.sizes.touch(),
                ..self.clone()
            },
        }
    }
}

impl Sizes {
    /// A target `side` points across, or [`target`](Self::target)'s where that is more:
    /// what a part of the Tools panel a finger presses takes. An icon is drawn at its own
    /// size in it; a text button's plate fills it.
    pub fn target_of(&self, side: f32) -> f32 {
        side.max(self.target)
    }

    /// These sizes with Touch mode's in place of those it names.
    fn touch(&self) -> Sizes {
        let mut sizes = toml::Table::try_from(self).expect("sizes are numbers");
        let touch: toml::Table = TOUCH.parse().expect("Touch mode's sizes parse; tested");
        if let Some(toml::Value::Table(over)) = touch.get("sizes") {
            merge(&mut sizes, over.clone());
        }
        sizes
            .try_into()
            .expect("Touch mode's sizes name only sizes; tested")
    }
}

impl Colors {
    /// The text on the photo's surround: whichever of `surround_text` and
    /// `surround_text_on_light` reads better on it.
    pub fn text_on_surround(&self) -> Color32 {
        self.text_on(self.photo_surround)
    }

    /// A step darker than `sunken`: the track of a settings slider, a well inside the
    /// well, as a scroll bar's (`docs/gui.md`, The Settings dialog). Each channel at four
    /// fifths; where `sunken` is black it stays black, and the track's `divider` edge
    /// draws it.
    pub fn sunken_deep(&self) -> Color32 {
        let [r, g, b, a] = self.sunken.to_srgba_unmultiplied();
        let step = |c: u8| (f32::from(c) * 0.8).round() as u8;
        Color32::from_rgba_unmultiplied(step(r), step(g), step(b), a)
    }

    fn text_on(&self, surround: Color32) -> Color32 {
        let (dark, light) = (self.surround_text, self.surround_text_on_light);
        if contrast(light, surround) > contrast(dark, surround) {
            light
        } else {
            dark
        }
    }
}

impl Theme {
    /// This theme with `background` behind the photo in place of its own surround, or as
    /// it is for None. The lesser marks keep the theme's colour where it reads 3:1 on the
    /// chosen grey, else take the caption's text, as a set Reject does.
    pub fn with_background(mut self, background: Option<Background>) -> Theme {
        if let Some(background) = background {
            let c = &mut self.colors;
            c.photo_surround = background.grey();
            if contrast(c.surround_text_secondary, c.photo_surround) < CONTROL {
                c.surround_text_secondary = c.text_on_surround();
            }
        }
        self
    }
}

/// A radius token as egui's corners, which are whole points from 0 to 255.
fn radius(r: f32) -> CornerRadius {
    CornerRadius::same(r.round().clamp(0.0, 255.0) as u8)
}

/// The WCAG contrast ratio of two opaque sRGB colours, from 1:1 to 21:1.
pub fn contrast(a: Color32, b: Color32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    let (hi, lo) = if la > lb { (la, lb) } else { (lb, la) };
    (hi + 0.05) / (lo + 0.05)
}

/// WCAG's relative luminance.
fn luminance(c: Color32) -> f32 {
    let [r, g, b, _] = c.to_srgba_unmultiplied();
    let linear = |v: u8| {
        let v = f32::from(v) / 255.0;
        if v <= 0.04045 {
            v / 12.92
        } else {
            ((v + 0.055) / 1.055).powf(2.4)
        }
    };
    0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b)
}

/// Merges `over` into `base`, table by table, so a theme file can override single tokens. A
/// token's value replaces the base's whole: a rule of the accent's family is never merged
/// key by key with the one it replaces.
fn merge(base: &mut toml::Table, over: toml::Table) {
    for (key, value) in over {
        match (base.get_mut(&key), value) {
            (Some(toml::Value::Table(b)), toml::Value::Table(o)) => b.extend(o),
            (_, value) => {
                base.insert(key, value);
            }
        }
    }
}

/// Colours as `#RRGGBB` or `#RRGGBBAA` in sRGB.
mod hex {
    use egui::Color32;
    use serde::{Deserialize, Deserializer, de::Error};

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Color32, D::Error> {
        let text = String::deserialize(d)?;
        parse(&text).ok_or_else(|| {
            D::Error::custom(format!(
                "\"{text}\" is not a colour: write #RRGGBB or #RRGGBBAA"
            ))
        })
    }

    pub fn parse(text: &str) -> Option<Color32> {
        let digits = text.strip_prefix('#')?;
        if !matches!(digits.len(), 6 | 8) || !digits.is_ascii() {
            return None;
        }
        let byte = |i: usize| u8::from_str_radix(&digits[i..i + 2], 16).ok();
        let alpha = if digits.len() == 8 { byte(6)? } else { 255 };
        Some(Color32::from_rgba_unmultiplied(
            byte(0)?,
            byte(2)?,
            byte(4)?,
            alpha,
        ))
    }

    /// An opaque colour written `#RRGGBB`, its digits in either case, as the accent a
    /// person chooses is kept and typed; None for any other text, `#RRGGBBAA` among them.
    pub fn read_rgb(text: &str) -> Option<Color32> {
        let digits = text.strip_prefix('#')?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return None;
        }
        parse(text)
    }

    /// `colour` as `#RRGGBB`, its digits upper case, as the theme files write theirs; its
    /// alpha left out.
    pub fn write_rgb(colour: Color32) -> String {
        let [r, g, b, _] = colour.to_array();
        format!("#{r:02X}{g:02X}{b:02X}")
    }
}

#[cfg(test)]
mod tests;
