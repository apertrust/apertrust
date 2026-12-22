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

//! The widgets a control or a setting is drawn with.

use serde::{Deserialize, Serialize};

use crate::painted::Primary;

#[cfg(doc)]
use super::Row;

/// A slider's track: a plain line, or a colour band where colour is the point.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Track {
    Plain,
    Temperature,
    Tint,
    Saturation,
    /// darktable's ramp from black to white over the control's whole range, as color
    /// balance rgb paints a wheel's luminance (`colorbalancergb.c:2070-2079`).
    Luminance,
    /// darktable's ramp of a wheel's chroma, from white to the hue the tool's control `hue`
    /// holds, in degrees, as color balance rgb paints it and repaints it as that hue changes
    /// (`paint_chroma_slider`, `colorbalancergb.c:1363-1389`, from `gui_changed`), spread
    /// over the span the slider shows, so a narrow soft range still reaches its hue.
    Chroma {
        hue: &'static str,
    },
    /// darktable's ramp of the hues of color balance rgb's Hue rows, over the control's whole
    /// range, 0° to 360°: each hue as the slider shows it, in Filmlight Yrg's colour model,
    /// at a chroma of 0.2 at most (`paint_hue_sliders`, `colorbalancergb.c:1392-1408`),
    /// the places the wheels' hue ring puts them.
    YrgHue,
    /// darktable's ramp of the hues of color calibration's custom illuminant, over the
    /// control's whole range, 0° to 360°: the light at each hue in CIE LCh(uv), at L 100
    /// and chroma 50, as its swatch paints it (`_update_xy_color`,
    /// `channelmixerrgb.c:3669-3706` at the commit decision 27 names). Painted by
    /// [`crate::painted`].
    IlluminantHue,
    /// darktable's ramp of the greys of each CIE L along the track, as it paints a target
    /// lightness's slider (`_paint_hue`, `exposure.c:1123-1151`), for a number in L.
    Lightness,
    /// darktable's track of a primary's hue, in degrees: the colours the working profile's
    /// primary turns through across the control's range (`_paint_hue_slider`), the tint's
    /// hue anchored at red's. Painted by [`crate::painted`].
    PrimaryHue(Primary),
    /// darktable's track of a primary's purity, in a percentage less 100: from white to
    /// that primary at the hue of the control `hue`, a number of degrees, and where the
    /// purity reaches 100 % (`_paint_purity_slider`). It follows `hue` as it moves.
    PrimaryPurity {
        primary: Primary,
        hue: &'static str,
    },
    /// darktable's track of the tint's purity, in a percentage: from white to red's
    /// direction at the hue of the control `hue`, reaching it at a fifth of the range.
    TintPurity {
        hue: &'static str,
    },
    /// darktable's AgX track of a primary's purity (`_update_hsv_for_purity`, painted by
    /// `_paint_slider_gradient`, `agx.c`): the HSV colour of the primary's hue, at full
    /// value, from no saturation to full across the track, or from full to none where
    /// `attenuate`, a fade's. Fixed: it follows no control. Painted by
    /// [`crate::painted::agx_stops`].
    AgxPurity {
        primary: Primary,
        attenuate: bool,
    },
    /// darktable's AgX track of a primary's hue shift (`_update_hsv_for_hue`): the primary's
    /// hue turned from −60° to +60° across the track, at 70 % saturation and full value, the
    /// other way where `reverse`, a hue back's. Fixed. Painted by
    /// [`crate::painted::agx_stops`].
    AgxHue {
        primary: Primary,
        reverse: bool,
    },
    /// darktable's track of one of the Colour equalizer's nodes on its sliders view
    /// (`_draw_sliders_saturation_gradient` and its siblings, `colorequal.c`), the colours
    /// of the node's range: a node's `channel` and place, 0 for red to 7 for magenta. It
    /// follows the control `shift`, Range shift, in degrees, which moves the node's hue
    /// (`_get_hue_node`). Painted by [`crate::painted`].
    Node {
        channel: NodeChannel,
        node: usize,
        shift: &'static str,
    },
}

/// Which of the Colour equalizer's three curves a node is on ([`Track::Node`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NodeChannel {
    Hue,
    Saturation,
    Lightness,
}

impl Track {
    /// The control whose value the track follows, repainted as it moves.
    pub const fn follows(self) -> Option<&'static str> {
        match self {
            Track::PrimaryPurity { hue, .. }
            | Track::TintPurity { hue }
            | Track::Chroma { hue } => Some(hue),
            Track::Node { shift, .. } => Some(shift),
            Track::Plain
            | Track::Temperature
            | Track::Tint
            | Track::YrgHue
            | Track::IlluminantHue
            | Track::Saturation
            | Track::Luminance
            | Track::Lightness
            | Track::PrimaryHue(_)
            | Track::AgxPurity { .. }
            | Track::AgxHue { .. } => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChoiceStyle {
    /// A drop-down list.
    List,
    /// Segments, for a few short options.
    Segmented,
}

/// The design system's painted widgets a definition can name; a third-party tool
/// chooses among them and ships no UI code.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Widget {
    Curve,
    ColourWheels,
    /// darktable's tone equalizer graph: its controls are bands in EV, numbers 1 EV apart
    /// up to +0 EV, the darkest first; it draws the tool's curve through them
    /// ([`crate::ProcessingTool::curve`] of the first), and a drag reaches as far as the
    /// curve is wide ([`crate::ProcessingTool::curve_width`]).
    Equalizer,
    /// The tone equalizer's zones' histogram alone, a read-only strip over the bands'
    /// range, −8 to 0 EV: the histogram and the warning signs the band graph draws behind
    /// its bands, from its tool's readout ([`crate::ProcessingDefinition::readouts`]). It
    /// edits no control.
    ZonesHistogram,
    /// Color balance rgb's graph of its three zones' weights over brightness, dark to
    /// light, read-only (`dt_iop_tonecurve_draw`, `colorbalancergb.c:1450-1600`): its
    /// controls are the shadows fall-off, the mid-tones centre and the highlights
    /// fall-off, in that order, numbers in percent, darktable's `shadows_weight`,
    /// `mask_grey_fulcrum` and `highlights_weight` times 100, each with a row of its own.
    /// It draws their weights from the values shown and edits none.
    TonalRanges,
    /// AgX's read-only strip (decision 141): the tone curve as the operation renders it
    /// over the input range, from Black point to White point, with the subject, and where
    /// the straight part ends at each side, marked as darktable's show curve draws them
    /// (`_agx_draw_curve`, `agx.c`). It names no control: the tool gives what it draws
    /// ([`crate::ProcessingTool::curve_strip`]) from all its values, and it edits none.
    AgxCurve,
    /// Sigmoid's read-only strip (decision 146): the tone curve as the operation renders it
    /// over −10 to +8 EV around middle grey, middle grey marked with a dashed line. It
    /// names no control: the tool gives the curve ([`crate::ProcessingTool::grey_strip`])
    /// from all its values, and it edits none. darktable draws no graph for sigmoid.
    SigmoidCurve,
    /// darktable's colour equalizer graph: its controls are a curve's nodes, numbers
    /// evenly spaced around the hue circle, red first; it draws them over their range,
    /// the tool's curve through them ([`crate::ProcessingTool::curve`] of the first) from
    /// where the first sits ([`crate::ProcessingTool::curve_offset`]), and what the tool
    /// paints behind it ([`crate::ProcessingTool::curve_paint`]).
    HueCurve,
    /// darktable's rgb levels graph (decision 150): its controls are a tab's black, grey
    /// and white, in that order, numbers from 0 to 1, each a handle under the graph and
    /// no row of its own. A handle moved reports where it was put, and the tool's
    /// [`crate::processing::levels::moved`] works out the levels that come of it.
    Levels,
    Swatches,
    /// History's steps, the edit's history as a list (decision 93).
    History,
    /// Scopes' graph with its buttons (decision 93): which graph, the scale, the channels
    /// and the clipping toggles are the graph's own state, kept in the app's settings.
    Scopes,
    /// Collections' top line: what is open, the recents to choose from, and ＋ (decision
    /// 93).
    CollectionsTopLine,
    /// Collections' Folders: its group, holding the open folder's tree in a list that
    /// grows with it up to a cap, then scrolls under the top line (decision 93).
    CollectionsGroups,
    /// The Styles tool's page (decision 106): the styles applied to the active photo, Find
    /// style, and the tree of the person's styles.
    Styles,
    /// Export's Target storage, File on disk the one that can be chosen until the other
    /// storages come, with no setting yet (decision 93).
    ExportStorage,
    /// Export's path line: the path field on one line with the folder button at its end
    /// and no visible label, the resolved file name its tooltip.
    ExportPath,
    /// Export's print and scale lines for Set size's mode, `[w] × [h] cm @ [dpi] dpi` with
    /// no label, or the scale's field; its line in pixels is a [`Row::Fields`].
    ExportSize,
    /// Export's groups still to come, Metadata and Multi-preset export, drawn disabled.
    ExportLater,
    /// Export's end: the Summary, the warnings, the Export button and its job's line.
    ExportEnd,
    /// The Metadata tool's Rating row in Basic, its five stars, drawn disabled until the
    /// global rating actions are built (decision 110).
    MetadataRating,
    /// Its Colour labels row in Basic, darktable's five label dots, drawn disabled the same
    /// way.
    MetadataLabels,
    /// Show on Map after its GPS group's facts, drawn disabled until the map comes.
    MetadataMap,
    /// The Info tool's card: the active photo's name, date, camera, lens, size and its five
    /// exposure values.
    Info,
    /// The Import tool's Places (decision 85): the cards and drives mounted as the sheet
    /// opened, then Pictures and Home.
    ImportPlaces,
    /// Its Folders: Collections' tree of the place chosen.
    ImportFolders,
    /// Its Import name, `import.job_code`: the text field row.
    ImportName,
    /// Its Folder, `import.base_folder`: the path row, its label above the field, its ⌄
    /// and the folder button.
    ImportFolder,
    /// Its Subfolder, `import.subfolder`: the path row, its label above the field, its ⌄.
    ImportSubfolder,
    /// Its File name, a path row drawn disabled while the original name is kept.
    ImportFileName,
}

impl Widget {
    /// Its id, snake_case, as a tool's main controls name it
    /// ([`super::ToolDefinition::main_controls`], decision 152): every row of the tool
    /// drawing it, as Curves' curve on each of its five tabs.
    pub const fn id(self) -> &'static str {
        match self {
            Widget::Curve => "curve",
            Widget::ColourWheels => "colour_wheels",
            Widget::Equalizer => "equalizer",
            Widget::ZonesHistogram => "zones_histogram",
            Widget::TonalRanges => "tonal_ranges",
            Widget::AgxCurve => "agx_curve",
            Widget::SigmoidCurve => "sigmoid_curve",
            Widget::HueCurve => "hue_curve",
            Widget::Levels => "levels",
            Widget::Swatches => "swatches",
            Widget::History => "history",
            Widget::Scopes => "scopes",
            Widget::CollectionsTopLine => "collections_top_line",
            Widget::CollectionsGroups => "collections_groups",
            Widget::Styles => "styles",
            Widget::ExportStorage => "export_storage",
            Widget::ExportPath => "export_path",
            Widget::ExportSize => "export_size",
            Widget::ExportLater => "export_later",
            Widget::ExportEnd => "export_end",
            Widget::MetadataRating => "metadata_rating",
            Widget::MetadataLabels => "metadata_labels",
            Widget::MetadataMap => "metadata_map",
            Widget::Info => "info",
            Widget::ImportPlaces => "import_places",
            Widget::ImportFolders => "import_folders",
            Widget::ImportName => "import_name",
            Widget::ImportFolder => "import_folder",
            Widget::ImportSubfolder => "import_subfolder",
            Widget::ImportFileName => "import_file_name",
        }
    }

    /// Whether it is a utility's own widget, drawn by its `UtilityTool::body`, which only a
    /// utility's page shows; the others are a processing tool's, drawn over its controls
    /// (decision 93).
    pub fn is_utility(self) -> bool {
        match self {
            Widget::History
            | Widget::Scopes
            | Widget::CollectionsTopLine
            | Widget::CollectionsGroups
            | Widget::Styles
            | Widget::ExportStorage
            | Widget::ExportPath
            | Widget::ExportSize
            | Widget::ExportLater
            | Widget::ExportEnd
            | Widget::MetadataRating
            | Widget::MetadataLabels
            | Widget::MetadataMap
            | Widget::Info
            | Widget::ImportPlaces
            | Widget::ImportFolders
            | Widget::ImportName
            | Widget::ImportFolder
            | Widget::ImportSubfolder
            | Widget::ImportFileName => true,
            Widget::Curve
            | Widget::ColourWheels
            | Widget::Equalizer
            | Widget::ZonesHistogram
            | Widget::TonalRanges
            | Widget::AgxCurve
            | Widget::SigmoidCurve
            | Widget::HueCurve
            | Widget::Levels
            | Widget::Swatches => false,
        }
    }
}
