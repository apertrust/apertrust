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

//! The icons: one-colour SVG files in `assets/icons`, compiled in, most derived from
//! Lucide's (each names its source, `assets/icons/LICENSE-Lucide` holds Lucide's notices)
//! and the rest drawn for Apertrust in Lucide's style. Each is rendered with resvg at the
//! exact pixel size it is drawn at, its lines [`STROKE`] points wide whatever that size,
//! cached, and tinted with a theme colour, so it follows the theme and stays sharp at any
//! scale (`docs/gui.md`, Themes). The files' rules are in `assets/icons/README.md`;
//! `Icon::file` maps each icon to its file.
//!
//! A [`Picture`] is an SVG in its own colours, never tinted, rendered the same way: the
//! app's full logo in About.

use std::collections::HashMap;

use egui::emath::GuiRounding as _;
use egui::{
    Color32, ColorImage, Id, Painter, Rect, Response, Role, Sense, TextureHandle, TextureOptions,
    Ui, WidgetInfo, pos2, vec2,
};
use resvg::{tiny_skia, usvg};

/// Every icon the design uses so far.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Icon {
    /// A section's open and closed state, pointing right; turned down when open.
    Chevron,
    /// A menu's ⌄.
    ChevronDown,
    /// ⌄ turned to point to the end, of the same size and weight: a closed collapsible
    /// group's chevron, which turns to ⌄ when it opens.
    ChevronEnd,
    /// ⌄ turned up, of the same size and weight: the Less line's, which hides the rows
    /// above it.
    ChevronUp,
    /// A step back, pointing left: a dialog's page back to the one before.
    Back,
    /// A choice list's ⌃⌄.
    UpDown,
    /// Auto.
    Wand,
    /// Auto adjust (decision 143): a processing tool's wand in its header, left of ↺. Its
    /// drawing fills Lucide's box where ↺'s leaves a margin, so it is drawn at 12 points
    /// to look ↺'s size at 14.
    WandSparkles,
    Reset,
    /// Compress History (decision 93): History's header button, left of ↺, Lucide's arrows
    /// folding in to an axis; its drawing fills the box as the wand's does, so it is drawn at
    /// 12 points to look ↺'s size at 14.
    CompressHistory,
    Presets,
    /// A field's button that chooses a folder, as the Export tool's path has: an open
    /// folder at the header's buttons' 14 points, told apart from [`Icon::Folder`],
    /// Collections' closed folder.
    ChooseFolder,
    /// Show in Finder, Explorer or Files: a file or a folder shown in the platform's file
    /// manager, as the Metadata tool's Folder row's end item, an arrow out of a box.
    ShowInFolder,
    /// A section's ⋯ options.
    Options,
    /// The tab bar's ⋮ options.
    OptionsVertical,
    /// » : more of something that doesn't fit, such as tabs.
    More,
    /// The Toolbar's », at its icons' 16 points: the actions that don't fit.
    ToolbarMore,
    /// The Toolbar's Update button: a circle with an arrow down, at the Toolbar's 16 points.
    Update,
    /// A quad's eyedropper: pick from the photo. Drawn at 12 points, as the wand, its
    /// drawing filling Lucide's box.
    Pick,
    /// The Select cursor's arrow (decision 104).
    Select,
    /// A hand, for panning; no cursor of the app's uses it.
    Pan,
    /// White Balance's picker cursor: the pipette with a thermometer at its right,
    /// its bottom level with the pipette's tip, no mark lower (decision 104). This icon's mark and those of
    /// the next eight reach past its square's end edge ([`Icon::overhang`]).
    PickWhiteBalance,
    /// Exposure's picker cursor: the pipette with a star of three lines (decision 104).
    PickExposure,
    /// Exposure's reference picker cursor: the pipette with a triangle (decision 104).
    PickExposureReference,
    /// Colour Calibration's picker cursor: the pipette with two horizontal bars (decision
    /// 104).
    PickColourCalibration,
    /// Colour Balance's Global hue picker cursor: the pipette with a ring and a dot at its
    /// centre (decision 104).
    PickColourBalanceGlobal,
    /// Colour Balance's Shadows hue picker cursor: the pipette with a filled disc (decision
    /// 104).
    PickColourBalanceShadows,
    /// Colour Balance's Mid-tones hue picker cursor: the pipette with a ring holding its left
    /// half filled (decision 104).
    PickColourBalanceMidTones,
    /// Colour Balance's Highlights hue picker cursor: the pipette with an empty ring (decision
    /// 104).
    PickColourBalanceHighlights,
    /// The Tone Equalizer's Adjust on the photo, its cursor and its button: the pipette with
    /// an up-down arrow (decisions 104 and 139).
    PickToneEqualizer,
    /// A picker that reads an area, Curves' Area and Levels' Fit to an area: the pipette with
    /// a frame's four corners at its right, as the cursors' marks, past the square's end edge
    /// ([`Icon::overhang`]).
    PickArea,
    /// A quad's line: draw on the photo.
    Line,
    Undo,
    Redo,
    /// Copy the edit: two sheets, as copying anything.
    Copy,
    /// Apply the copied edit: a clipboard with an arrow, as pasting anything.
    Apply,
    Import,
    Export,
    Settings,
    /// The viewer bar: every selected photo side by side.
    PhotosSelected,
    /// The viewer bar: the proof margin.
    ProofMargin,
    /// The viewer bar's Overlays (decision 133): an eye inside a viewfinder's corners.
    Overlays,
    /// A grid of thirds in a frame: a tool's guide settings, and a tab of a person's own with
    /// no icon.
    Grid,
    /// The Toolbar's Guides (decision 92): two lines each way at the thirds, the rule of thirds.
    Guides,
    /// The Toolbar's Browser, a window with the Browser's strip, three thumbnails in it,
    /// where Browser Position puts it: at the left, the right or the bottom.
    BrowserLeft,
    BrowserRight,
    BrowserBottom,
    /// The Toolbar's Tools, a window with the Tools panel's wider column, two sliders in it,
    /// where Tools Panel Position puts it: at the right or the left.
    ToolsPanelRight,
    ToolsPanelLeft,
    /// The Toolbar's Grid, the Browser covering the Viewer: a window with the Tools panel's
    /// column where Tools Panel Position puts it, six thumbnails in the room beside it, two
    /// across and three down: the column at the right, or at the left, mirrored.
    BrowserGrid,
    BrowserGridLeft,
    /// A row's grip: six dots, the mark a list's row is dragged by (the visual editor for
    /// workspaces).
    GripVertical,
    /// A tool pinned in its tab (decision 96): a pin, filled while it is pinned
    /// ([`Icon::filled`]).
    Pin,
    /// A new layer.
    Plus,
    /// A place taken out of a list, as the Import tool's Places' − (decision 85).
    Minus,
    ZoomIn,
    ZoomOut,
    /// The browser bar's Sort, showing the direction: lines narrow to wide under an arrow
    /// up, and wide to narrow over an arrow down.
    SortAscending,
    SortDescending,
    /// A small check: a menu item that is checked.
    Check,
    /// A triangle with a mark: something went wrong, as the jobs spinner and a job's row say
    /// of a failed job.
    Warning,
    /// A lock: a photo open for viewing only, in the caption under it.
    Lock,
    /// A pencil: a photo with an edit, on its cell in the Browser.
    Edited,
    /// Two tall strokes folded into a shallow >, drawn for Apertrust: before the title of
    /// an options group, a tool's own settings (decision 100), at 14 points, as the header's
    /// icon buttons' icons.
    OptionsGroup,
    /// A crossed-out eye: the Tools panel's Hidden tab, which holds the tools in no tab
    /// (decision 96).
    EyeOff,
    /// A star: a point of a photo's rating, under its thumbnail; filled for each point.
    Star,
    /// A crossed circle: a photo's reject mark, under its thumbnail.
    Reject,
    /// A ticked circle: the Import sheet's mark on a photo imported before (decision 85).
    ImportedBefore,
    /// A circle: a colour label (decision 110).
    Label,
    /// A bolt, and a crossed one: the flash fired, or it did not, after the camera in the
    /// Info tool.
    Flash,
    FlashOff,
    /// darktable's orientation buttons: a square's corner with an arrow turning
    /// anticlockwise and clockwise, so as not to be read as Reset's circular arrow, and two
    /// triangles mirrored across a vertical and a horizontal line.
    RotateLeft,
    RotateRight,
    FlipHorizontal,
    FlipVertical,
    /// A list with a turning arrow: AgX's menu of primaries to start again from.
    PrimariesMenu,
    /// darktable's camera: AgX's Read exposure, which reads the exposure the camera and
    /// the Exposure tool give.
    Camera,
    /// Rotate and Perspective's cursors (decision 107): Freehand rotation, Lucide's
    /// `rotate-cw-square` with the same arrow at the opposite corner; Straighten, the same
    /// with a level line across its middle; Vertical, two converging uprights; Horizontal,
    /// two converging levels; Rectangle, a grid's four lines.
    FreehandRotation,
    Straighten,
    StructureVertical,
    StructureHorizontal,
    StructureRectangle,
    /// A rectangle wider than tall, and one taller than wide: Crop's frame's way up.
    Landscape,
    Portrait,
    /// Two crossing corners: Crop's cursor and its photo mode's button (decision 124).
    Crop,
    /// A graph of values, a line over its axes: the second view of Show as (`ShowAs`).
    Graph,
    /// A colour wheel with its point off the centre: Colour Balance's second view of Show
    /// as, its colour wheels (decision 138).
    Wheels,
    /// An eye: a view of the tool's own shown on the photo, as the Tone Equalizer's Show
    /// zones.
    Eye,
    /// A swatch book: the mark of each style applied to the active photo, in the Styles
    /// tool.
    SwatchBook,
    /// The Tools panel's tabs (decision 38): the Complete workspace's Photos, Adjust, Detail,
    /// Geometry, Effects, Raw and History; darktable's four module groups, base, color,
    /// correct and effect, in darktable's shapes and one colour, for a workspace's tabs to
    /// name; and Apertrust's own. `Adjust` is the Settings dialog's Editing page.
    Photos,
    Sliders,
    Adjust,
    Detail,
    Compass,
    Sparkles,
    Raw,
    Base,
    Color,
    Correct,
    Effect,
    History,
    Folder,
    Metadata,
    /// The open kind that comes with the library, beside `Folder`: a library.
    Library,
    /// A magnifier: the Tools panel's search field and Find's tab.
    Search,
    /// The round ?: a footer's Help, opening its topic in the Apertrust Guide (decision 97).
    Help,
    /// The round i: the Info tool's, in its header's slot (decision 115).
    Info,
    /// An open book: the Toolbar's Learn and its panel's Apertrust Guide (decision 97).
    Learn,
    /// A window with its top strip: the Toolbar's tile in Learn's panel.
    Toolbar,
    /// One photo: Collections' top line while a photo is open alone.
    Photo,
    /// A photo struck through: the Browser's empty state, a folder with no raws.
    PhotoOff,
    /// The scopes' graphs: the histogram, the waveform, the RGB parade, the vectorscope.
    Histogram,
    Waveform,
    Parade,
    Vectorscope,
    /// The histogram's logarithmic scale.
    LogScale,
    /// The scopes' clipping overlays: shadows at black, highlights at white.
    ClipShadows,
    ClipHighlights,
    /// Clipping warnings, the overlays on the photo: the Toolbar's button (decision 92).
    ClipWarnings,
    /// The window's caption buttons, where the app draws them: minimise, maximise,
    /// restore a maximised window, close, as Windows draws its own.
    Minimise,
    Maximise,
    Restore,
    Close,
    /// The same four in Linux's style (`CaptionStyle::Linux`), symbolic glyphs after
    /// Adwaita's, on Lucide's grid and with its stroke.
    MinimiseLinux,
    MaximiseLinux,
    RestoreLinux,
    CloseLinux,
    /// The Toolbar's ☰ on Windows and Linux, which opens the menus where the menu button
    /// setting asks for it.
    Menu,
    /// A section header's tooltip's rows (`docs/gui.md`, The header's tooltip): a tag for
    /// Kind, a sun for Works on, columns for a utility's Measures, and darktable's input,
    /// process and output as an arrow into a line, a dot in a circle and an arrow out of a
    /// line.
    Kind,
    WorksOn,
    Measures,
    Input,
    Process,
    Output,
    /// The app's icon in one colour, its rounded square with the Slider A cut out of it:
    /// the Toolbar's menu button on Windows and Linux, the one icon of a filled shape, not
    /// lines (`assets/icons/README.md`).
    AppIcon,
    /// The small ▾ after the app's icon on the menu button.
    Caret,
    /// The Interface setting's options in Settings: Standard's laptop and Touch's tablet.
    Laptop,
    Tablet,
    /// The Slider marker setting's options in Settings, each the marker's own shape: the
    /// triangle pointing up as the slider draws it, a circle, a rounded square.
    MarkerTriangle,
    MarkerCircle,
    MarkerSquare,
    /// The Settings dialog's page tabs (`docs/gui.md`, Settings): Processing's chip,
    /// Storage's drive, Shortcuts' keyboard and AI's chip.
    Cpu,
    HardDrive,
    Keyboard,
    CpuAi,
    /// Filled forms, drawn only to show a state: an icon
    /// button that is on, a rating's points (`Icon::filled`).
    PhotosSelectedFilled,
    ProofMarginFilled,
    OverlaysFilled,
    GridFilled,
    StarFilled,
    PickFilled,
    LineFilled,
    PinFilled,
    BrowserLeftFilled,
    BrowserRightFilled,
    BrowserBottomFilled,
    ToolsPanelRightFilled,
    ToolsPanelLeftFilled,
    BrowserGridFilled,
    BrowserGridLeftFilled,
    /// Two arrows apart on a line: a flexible space's tile in the Toolbar's customise mode
    /// (decision 92).
    MoveHorizontal,
    /// The 33 icons a tab may take beside the ones the app already draws (decision 96),
    /// each Lucide's: the Customise Workspace window's picker lists them, none on any
    /// button.
    Palette,
    Contrast,
    SunMoon,
    Droplet,
    Blend,
    Layers,
    Aperture,
    Paintbrush,
    PenTool,
    Shapes,
    User,
    Users,
    ScanFace,
    MountainSnow,
    Trees,
    Building,
    Flower,
    Leaf,
    Bird,
    PawPrint,
    Car,
    MoonStar,
    CloudSun,
    Snowflake,
    Waves,
    Utensils,
    Shirt,
    Gem,
    Heart,
    Bookmark,
    Briefcase,
    Printer,
    Globe,
}

impl Icon {
    pub const ALL: [Icon; 194] = [
        Icon::Chevron,
        Icon::ChevronDown,
        Icon::ChevronEnd,
        Icon::ChevronUp,
        Icon::Back,
        Icon::UpDown,
        Icon::Wand,
        Icon::WandSparkles,
        Icon::Reset,
        Icon::CompressHistory,
        Icon::Presets,
        Icon::ChooseFolder,
        Icon::ShowInFolder,
        Icon::Options,
        Icon::OptionsVertical,
        Icon::More,
        Icon::ToolbarMore,
        Icon::Update,
        Icon::Pick,
        Icon::Select,
        Icon::Pan,
        Icon::PickWhiteBalance,
        Icon::PickExposure,
        Icon::PickExposureReference,
        Icon::PickColourCalibration,
        Icon::PickColourBalanceGlobal,
        Icon::PickColourBalanceShadows,
        Icon::PickColourBalanceMidTones,
        Icon::PickColourBalanceHighlights,
        Icon::PickToneEqualizer,
        Icon::PickArea,
        Icon::Line,
        Icon::Undo,
        Icon::Redo,
        Icon::Copy,
        Icon::Apply,
        Icon::Import,
        Icon::Export,
        Icon::Settings,
        Icon::PhotosSelected,
        Icon::ProofMargin,
        Icon::Overlays,
        Icon::Grid,
        Icon::Guides,
        Icon::BrowserLeft,
        Icon::BrowserRight,
        Icon::BrowserBottom,
        Icon::ToolsPanelRight,
        Icon::ToolsPanelLeft,
        Icon::BrowserGrid,
        Icon::BrowserGridLeft,
        Icon::GripVertical,
        Icon::Pin,
        Icon::Plus,
        Icon::Minus,
        Icon::ZoomIn,
        Icon::ZoomOut,
        Icon::SortAscending,
        Icon::SortDescending,
        Icon::Check,
        Icon::Warning,
        Icon::Lock,
        Icon::Edited,
        Icon::OptionsGroup,
        Icon::EyeOff,
        Icon::Star,
        Icon::Reject,
        Icon::ImportedBefore,
        Icon::Label,
        Icon::Flash,
        Icon::FlashOff,
        Icon::RotateLeft,
        Icon::RotateRight,
        Icon::FlipHorizontal,
        Icon::FlipVertical,
        Icon::PrimariesMenu,
        Icon::Camera,
        Icon::FreehandRotation,
        Icon::Straighten,
        Icon::StructureVertical,
        Icon::StructureHorizontal,
        Icon::StructureRectangle,
        Icon::Landscape,
        Icon::Portrait,
        Icon::Crop,
        Icon::SwatchBook,
        Icon::Graph,
        Icon::Wheels,
        Icon::Eye,
        Icon::Photos,
        Icon::Sliders,
        Icon::Adjust,
        Icon::Detail,
        Icon::Compass,
        Icon::Sparkles,
        Icon::Raw,
        Icon::Base,
        Icon::Color,
        Icon::Correct,
        Icon::Effect,
        Icon::History,
        Icon::Folder,
        Icon::Metadata,
        Icon::Library,
        Icon::Search,
        Icon::Help,
        Icon::Info,
        Icon::Learn,
        Icon::Toolbar,
        Icon::Photo,
        Icon::PhotoOff,
        Icon::Histogram,
        Icon::Waveform,
        Icon::Parade,
        Icon::Vectorscope,
        Icon::LogScale,
        Icon::ClipShadows,
        Icon::ClipHighlights,
        Icon::ClipWarnings,
        Icon::Minimise,
        Icon::Maximise,
        Icon::Restore,
        Icon::Close,
        Icon::MinimiseLinux,
        Icon::MaximiseLinux,
        Icon::RestoreLinux,
        Icon::CloseLinux,
        Icon::Menu,
        Icon::Kind,
        Icon::WorksOn,
        Icon::Measures,
        Icon::Input,
        Icon::Process,
        Icon::Output,
        Icon::AppIcon,
        Icon::Caret,
        Icon::Laptop,
        Icon::Tablet,
        Icon::MarkerTriangle,
        Icon::MarkerCircle,
        Icon::MarkerSquare,
        Icon::PhotosSelectedFilled,
        Icon::ProofMarginFilled,
        Icon::OverlaysFilled,
        Icon::GridFilled,
        Icon::StarFilled,
        Icon::PickFilled,
        Icon::LineFilled,
        Icon::PinFilled,
        Icon::Cpu,
        Icon::HardDrive,
        Icon::Keyboard,
        Icon::CpuAi,
        Icon::BrowserLeftFilled,
        Icon::BrowserRightFilled,
        Icon::BrowserBottomFilled,
        Icon::ToolsPanelRightFilled,
        Icon::ToolsPanelLeftFilled,
        Icon::BrowserGridFilled,
        Icon::BrowserGridLeftFilled,
        Icon::MoveHorizontal,
        Icon::Palette,
        Icon::Contrast,
        Icon::SunMoon,
        Icon::Droplet,
        Icon::Blend,
        Icon::Layers,
        Icon::Aperture,
        Icon::Paintbrush,
        Icon::PenTool,
        Icon::Shapes,
        Icon::User,
        Icon::Users,
        Icon::ScanFace,
        Icon::MountainSnow,
        Icon::Trees,
        Icon::Building,
        Icon::Flower,
        Icon::Leaf,
        Icon::Bird,
        Icon::PawPrint,
        Icon::Car,
        Icon::MoonStar,
        Icon::CloudSun,
        Icon::Snowflake,
        Icon::Waves,
        Icon::Utensils,
        Icon::Shirt,
        Icon::Gem,
        Icon::Heart,
        Icon::Bookmark,
        Icon::Briefcase,
        Icon::Printer,
        Icon::Globe,
    ];

    /// The icons the app has only for a tab to take (decision 96), the last 33 of
    /// [`ALL`](Self::ALL), Palette to Globe, in the order the tab icon picker lists them.
    pub const FOR_TABS: &'static [Icon] = Icon::ALL.split_at(Icon::ALL.len() - 33).1;

    /// The icon's filled form, which shows a state: an
    /// icon button that is on (a toggle, a quad's picker, a button whose menu is open) or a
    /// rating's point. An icon without one is its own: one of lines and dots alone, as ⋯, ☰
    /// and », has no shape to fill, and the Tools panel's tab icons, whose chosen tab is
    /// shown by its outline in the accent.
    pub fn filled(self) -> Icon {
        match self {
            Icon::PhotosSelected => Icon::PhotosSelectedFilled,
            Icon::ProofMargin => Icon::ProofMarginFilled,
            Icon::Overlays => Icon::OverlaysFilled,
            Icon::Grid => Icon::GridFilled,
            Icon::Star => Icon::StarFilled,
            Icon::Pick => Icon::PickFilled,
            Icon::Line => Icon::LineFilled,
            Icon::Pin => Icon::PinFilled,
            Icon::BrowserLeft => Icon::BrowserLeftFilled,
            Icon::BrowserRight => Icon::BrowserRightFilled,
            Icon::BrowserBottom => Icon::BrowserBottomFilled,
            Icon::ToolsPanelRight => Icon::ToolsPanelRightFilled,
            Icon::ToolsPanelLeft => Icon::ToolsPanelLeftFilled,
            Icon::BrowserGrid => Icon::BrowserGridFilled,
            Icon::BrowserGridLeft => Icon::BrowserGridLeftFilled,
            other => other,
        }
    }

    /// The icon's name in code, its own file's name without `.svg`; never shown to users.
    pub fn name(self) -> &'static str {
        self.file().name
    }

    /// How far its drawing may reach past the end and bottom edges of its square, in units of
    /// its 24-unit box: a picker cursor's mark, past the end. It is painted there, outside the rect the
    /// icon is laid out in ([`paint_stroked`](Self::paint_stroked)).
    pub fn overhang(self) -> f32 {
        self.file().overhang
    }

    /// The side of the square it is drawn in by default, in points. Its file's design box
    /// is Lucide's 24 units, but for the app icon's, the caret's and Windows' caption
    /// buttons', which are their size.
    pub fn size(self) -> f32 {
        self.file().size
    }

    /// The icon's SVG file's text, in Lucide's 24-unit box, its colour `currentColor`.
    pub(crate) fn source(self) -> &'static str {
        self.file().source
    }

    /// Whether the icon keeps a design box and stroke of its own rather than Lucide's: the
    /// app's icon and its caret, and the window's caption buttons in Windows' style, drawn
    /// as Windows draws its own. Linux's keep Lucide's.
    pub(crate) fn keeps_its_box(self) -> bool {
        matches!(
            self,
            Icon::AppIcon
                | Icon::Caret
                | Icon::Minimise
                | Icon::Maximise
                | Icon::Restore
                | Icon::Close
        )
    }

    /// The Lucide icon the icon's file is derived from; None for one drawn for Apertrust.
    pub fn lucide(self) -> Option<&'static str> {
        self.file().lucide
    }

    /// The one place each icon is mapped to its file, `assets/icons/<name>.svg`: its
    /// name, the size it is drawn at, the file's text and the Lucide icon it is derived
    /// from, which the file's first line names (`assets/icons/README.md`).
    #[expect(
        clippy::too_many_lines,
        reason = "declarations of data: one arm per icon, its file"
    )]
    fn file(self) -> File {
        macro_rules! derived {
            ($name:literal, $lucide:literal, $size:literal) => {
                File {
                    name: $name,
                    size: $size,
                    source: include_str!(concat!("../assets/icons/", $name, ".svg")),
                    lucide: Some($lucide),
                    overhang: 0.0,
                }
            };
        }
        // A picker cursor's or area picker's: the pipette of Lucide's box with a mark that reaches past it.
        macro_rules! marked {
            ($name:literal, $size:literal) => {
                File {
                    name: $name,
                    size: $size,
                    source: include_str!(concat!("../assets/icons/", $name, ".svg")),
                    lucide: Some("pipette"),
                    overhang: MARK_OVERHANG,
                }
            };
        }
        macro_rules! own {
            ($name:literal, $size:literal) => {
                File {
                    name: $name,
                    size: $size,
                    source: include_str!(concat!("../assets/icons/", $name, ".svg")),
                    lucide: None,
                    overhang: 0.0,
                }
            };
        }
        match self {
            Icon::Chevron => derived!("chevron", "chevron-right", 12.0),
            Icon::ChevronDown => derived!("chevron-down", "chevron-down", 10.0),
            Icon::ChevronEnd => derived!("chevron-end", "chevron-right", 10.0),
            Icon::ChevronUp => derived!("chevron-up", "chevron-up", 10.0),
            Icon::Back => derived!("back", "chevron-left", 12.0),
            Icon::UpDown => derived!("up-down", "chevrons-up-down", 12.0),
            Icon::Wand => derived!("wand", "wand", 14.0),
            Icon::WandSparkles => derived!("wand-sparkles", "wand-sparkles", 12.0),
            Icon::Reset => derived!("reset", "rotate-ccw", 14.0),
            Icon::CompressHistory => {
                derived!("compress-history", "arrows-to-axis-dashed-horizontal", 12.0)
            }
            Icon::Presets => derived!("presets", "menu", 14.0),
            Icon::ChooseFolder => derived!("folder-open", "folder-open", 14.0),
            Icon::ShowInFolder => derived!("external-link", "external-link", 14.0),
            Icon::Options => derived!("options", "ellipsis", 14.0),
            Icon::OptionsVertical => derived!("options-vertical", "ellipsis-vertical", 14.0),
            Icon::More => derived!("more", "chevrons-right", 14.0),
            Icon::ToolbarMore => derived!("toolbar-more", "chevrons-right", 16.0),
            Icon::Update => derived!("update", "circle-arrow-down", 16.0),
            Icon::Pick => derived!("pick", "pipette", 12.0),
            Icon::Select => derived!("select", "mouse-pointer-2", 16.0),
            Icon::Pan => derived!("pan", "hand", 16.0),
            Icon::PickWhiteBalance => marked!("pick-white-balance", 16.0),
            Icon::PickExposure => marked!("pick-exposure", 16.0),
            Icon::PickExposureReference => marked!("pick-exposure-reference", 16.0),
            Icon::PickColourCalibration => marked!("pick-colour-calibration", 16.0),
            Icon::PickColourBalanceGlobal => marked!("pick-colour-balance-global", 16.0),
            Icon::PickColourBalanceShadows => marked!("pick-colour-balance-shadows", 16.0),
            Icon::PickColourBalanceMidTones => marked!("pick-colour-balance-mid-tones", 16.0),
            Icon::PickColourBalanceHighlights => {
                marked!("pick-colour-balance-highlights", 16.0)
            }
            Icon::PickToneEqualizer => marked!("pick-tone-equalizer", 16.0),
            Icon::PickArea => marked!("pick-area", 12.0),
            Icon::Line => own!("line", 14.0),
            Icon::Undo => derived!("undo", "undo-2", 16.0),
            Icon::Redo => derived!("redo", "redo-2", 16.0),
            Icon::Copy => own!("copy", 16.0),
            Icon::Apply => own!("apply", 16.0),
            Icon::Import => derived!("import", "download", 16.0),
            Icon::Export => derived!("export", "upload", 16.0),
            Icon::Settings => derived!("settings", "settings", 16.0),
            Icon::PhotosSelected => derived!("photos-selected", "layout-grid", 16.0),
            Icon::ProofMargin => own!("proof-margin", 16.0),
            Icon::Overlays => derived!("overlays", "scan-eye", 16.0),
            Icon::Grid => derived!("grid", "grid-3x3", 16.0),
            Icon::Guides => derived!("guides", "frame", 16.0),
            Icon::BrowserLeft => derived!("browser-left", "panel-left", 16.0),
            Icon::BrowserRight => derived!("browser-right", "panel-right", 16.0),
            Icon::BrowserBottom => derived!("browser-bottom", "panel-bottom", 16.0),
            Icon::ToolsPanelRight => derived!("tools-panel-right", "panel-right", 16.0),
            Icon::ToolsPanelLeft => derived!("tools-panel-left", "panel-left", 16.0),
            Icon::BrowserGrid => derived!("browser-grid", "panel-right", 16.0),
            Icon::BrowserGridLeft => derived!("browser-grid-left", "panel-left", 16.0),
            Icon::GripVertical => derived!("grip-vertical", "grip-vertical", 14.0),
            Icon::Pin => derived!("pin", "pin", 14.0),
            Icon::Plus => derived!("plus", "plus", 14.0),
            Icon::Minus => derived!("minus", "minus", 14.0),
            // Their files mirrored, the lens at the top right and the handle at the bottom left.
            Icon::ZoomIn => derived!("zoom-in", "zoom-in", 16.0),
            Icon::ZoomOut => derived!("zoom-out", "zoom-out", 16.0),
            Icon::SortAscending => derived!("sort-ascending", "arrow-up-narrow-wide", 16.0),
            Icon::SortDescending => derived!("sort-descending", "arrow-down-wide-narrow", 16.0),
            Icon::Check => derived!("check", "check", 10.0),
            Icon::Warning => derived!("warning", "triangle-exclamation-point", 12.0),
            Icon::Lock => derived!("lock", "lock", 12.0),
            Icon::Edited => derived!("edited", "pencil", 12.0),
            Icon::OptionsGroup => own!("options-group", 14.0),
            Icon::EyeOff => derived!("eye-off", "eye-off", 22.0),
            Icon::Star => derived!("star", "star", 12.0),
            Icon::Reject => derived!("reject", "circle-x", 12.0),
            Icon::ImportedBefore => derived!("imported-before", "circle-check", 12.0),
            Icon::Label => derived!("label", "circle", 12.0),
            Icon::Flash => derived!("flash", "zap", 12.0),
            Icon::FlashOff => derived!("flash-off", "zap-off", 12.0),
            Icon::RotateLeft => derived!("rotate-left", "rotate-cw-square", 14.0),
            Icon::RotateRight => derived!("rotate-right", "rotate-cw-square", 14.0),
            Icon::FlipHorizontal => derived!(
                "flip-horizontal",
                "triangles-centerline-dashed-vertical",
                14.0
            ),
            Icon::FlipVertical => derived!(
                "flip-vertical",
                "triangles-centerline-dashed-horizontal",
                14.0
            ),
            Icon::PrimariesMenu => derived!("primaries-menu", "list-restart", 14.0),
            Icon::Camera => derived!("camera", "camera", 14.0),
            Icon::FreehandRotation => derived!("freehand-rotation", "rotate-cw-square", 14.0),
            Icon::Straighten => derived!("straighten", "rotate-cw-square", 14.0),
            Icon::Crop => derived!("crop", "crop", 14.0),
            Icon::StructureVertical => own!("structure-vertical", 14.0),
            Icon::StructureHorizontal => own!("structure-horizontal", 14.0),
            Icon::StructureRectangle => own!("structure-rectangle", 14.0),
            Icon::Landscape => derived!("landscape", "rectangle-horizontal", 14.0),
            Icon::Portrait => derived!("portrait", "rectangle-vertical", 14.0),
            Icon::SwatchBook => derived!("swatch-book", "swatch-book", 12.0),
            Icon::Photos => derived!("photos", "images", 22.0),
            Icon::Sliders => derived!("sliders", "sliders-horizontal", 22.0),
            Icon::Graph => derived!("graph", "chart-spline", 14.0),
            Icon::Wheels => own!("wheels", 14.0),
            Icon::Eye => derived!("eye", "eye", 14.0),
            Icon::Adjust => derived!("adjust", "settings-2", 22.0),
            Icon::Detail => derived!("detail", "focus", 22.0),
            Icon::Compass => derived!("compass", "drafting-compass", 22.0),
            Icon::Sparkles => derived!("sparkles", "sparkles", 22.0),
            Icon::Raw => derived!("raw", "film", 22.0),
            Icon::Base => own!("base", 22.0),
            Icon::Color => own!("color", 22.0),
            Icon::Correct => own!("correct", 22.0),
            Icon::Effect => own!("effect", 22.0),
            Icon::History => derived!("history", "rotate-ccw-clock", 22.0),
            Icon::Folder => derived!("folder", "folder", 22.0),
            Icon::Metadata => derived!("metadata", "tag", 22.0),
            Icon::Library => derived!("library", "library", 16.0),
            Icon::Search => derived!("search", "search", 16.0),
            Icon::Help => derived!("help", "circle-question-mark", 16.0),
            Icon::Info => derived!("info", "info", 16.0),
            Icon::Learn => derived!("learn", "book-open", 16.0),
            Icon::Toolbar => derived!("toolbar", "panel-top", 16.0),
            Icon::Photo => derived!("photo", "image", 14.0),
            Icon::PhotoOff => derived!("photo-off", "image-off", 16.0),
            Icon::Histogram => own!("histogram", 14.0),
            Icon::Waveform => own!("waveform", 14.0),
            Icon::Parade => own!("parade", 14.0),
            Icon::Vectorscope => own!("vectorscope", 14.0),
            Icon::LogScale => own!("log-scale", 14.0),
            Icon::ClipShadows => own!("clip-shadows", 12.0),
            Icon::ClipHighlights => own!("clip-highlights", 12.0),
            Icon::ClipWarnings => own!("clip-warnings", 16.0),
            Icon::Minimise => own!("minimise", 10.0),
            Icon::Maximise => own!("maximise", 10.0),
            Icon::Restore => own!("restore", 10.0),
            Icon::Close => own!("close", 10.0),
            Icon::MinimiseLinux => own!("minimise-linux", 16.0),
            Icon::MaximiseLinux => own!("maximise-linux", 16.0),
            Icon::RestoreLinux => own!("restore-linux", 16.0),
            Icon::CloseLinux => own!("close-linux", 16.0),
            Icon::Menu => derived!("menu", "menu", 16.0),
            Icon::Kind => derived!("kind", "tag", 13.0),
            Icon::WorksOn => derived!("works-on", "sun", 13.0),
            Icon::Measures => derived!("measures", "chart-column", 13.0),
            Icon::Input => derived!("input", "arrow-right-to-line", 12.0),
            Icon::Process => derived!("process", "circle-dot", 12.0),
            Icon::Output => derived!("output", "arrow-right-from-line", 12.0),
            Icon::AppIcon => own!("app-icon", 20.0),
            Icon::Caret => own!("caret", 8.0),
            Icon::Laptop => derived!("laptop", "laptop", 16.0),
            Icon::Tablet => derived!("tablet", "tablet", 16.0),
            Icon::MarkerTriangle => own!("marker-triangle", 16.0),
            Icon::MarkerCircle => own!("marker-circle", 16.0),
            Icon::MarkerSquare => own!("marker-square", 16.0),
            Icon::PhotosSelectedFilled => derived!("photos-selected-filled", "layout-grid", 16.0),
            Icon::ProofMarginFilled => own!("proof-margin-filled", 16.0),
            Icon::OverlaysFilled => derived!("overlays-filled", "scan-eye", 16.0),
            Icon::GridFilled => derived!("grid-filled", "grid-3x3", 16.0),
            Icon::StarFilled => derived!("star-filled", "star", 12.0),
            Icon::PickFilled => derived!("pick-filled", "pipette", 12.0),
            Icon::LineFilled => own!("line-filled", 14.0),
            Icon::PinFilled => derived!("pin-filled", "pin", 14.0),
            Icon::Cpu => derived!("cpu", "cpu", 16.0),
            Icon::HardDrive => derived!("hard-drive", "hard-drive", 16.0),
            Icon::Keyboard => derived!("keyboard", "keyboard", 16.0),
            Icon::CpuAi => derived!("cpu-ai", "cpu-ai", 16.0),
            Icon::BrowserLeftFilled => derived!("browser-left-filled", "panel-left", 16.0),
            Icon::BrowserRightFilled => derived!("browser-right-filled", "panel-right", 16.0),
            Icon::BrowserBottomFilled => {
                derived!("browser-bottom-filled", "panel-bottom", 16.0)
            }
            Icon::ToolsPanelRightFilled => {
                derived!("tools-panel-right-filled", "panel-right", 16.0)
            }
            Icon::ToolsPanelLeftFilled => derived!("tools-panel-left-filled", "panel-left", 16.0),
            Icon::BrowserGridFilled => derived!("browser-grid-filled", "panel-right", 16.0),
            Icon::BrowserGridLeftFilled => {
                derived!("browser-grid-left-filled", "panel-left", 16.0)
            }
            Icon::MoveHorizontal => derived!("move-horizontal", "move-horizontal", 14.0),
            Icon::Palette => derived!("palette", "palette", 22.0),
            Icon::Contrast => derived!("contrast", "contrast", 22.0),
            Icon::SunMoon => derived!("sun-moon", "sun-moon", 22.0),
            Icon::Droplet => derived!("droplet", "droplet", 22.0),
            Icon::Blend => derived!("blend", "blend", 22.0),
            Icon::Layers => derived!("layers", "layers", 22.0),
            Icon::Aperture => derived!("aperture", "aperture", 22.0),
            Icon::Paintbrush => derived!("paintbrush", "paintbrush", 22.0),
            Icon::PenTool => derived!("pen-tool", "pen-tool", 22.0),
            Icon::Shapes => derived!("shapes", "shapes", 22.0),
            Icon::User => derived!("user", "user", 22.0),
            Icon::Users => derived!("users", "users", 22.0),
            Icon::ScanFace => derived!("scan-face", "scan-face", 22.0),
            Icon::MountainSnow => derived!("mountain-snow", "mountain-snow", 22.0),
            Icon::Trees => derived!("trees", "trees", 22.0),
            Icon::Building => derived!("building", "building-complex", 22.0),
            Icon::Flower => derived!("flower-2", "flower-2", 22.0),
            Icon::Leaf => derived!("leaf", "leaf", 22.0),
            Icon::Bird => derived!("bird", "bird", 22.0),
            Icon::PawPrint => derived!("paw-print", "paw-print", 22.0),
            Icon::Car => derived!("car", "car", 22.0),
            Icon::MoonStar => derived!("moon-star", "moon-star", 22.0),
            Icon::CloudSun => derived!("cloud-sun", "cloud-sun", 22.0),
            Icon::Snowflake => derived!("snowflake", "snowflake", 22.0),
            Icon::Waves => derived!("waves", "waves-horizontal", 22.0),
            Icon::Utensils => derived!("utensils", "utensils", 22.0),
            Icon::Shirt => derived!("shirt", "shirt", 22.0),
            Icon::Gem => derived!("gem", "gem", 22.0),
            Icon::Heart => derived!("heart", "heart", 22.0),
            Icon::Bookmark => derived!("bookmark", "bookmark", 22.0),
            Icon::Briefcase => derived!("briefcase", "briefcase", 22.0),
            Icon::Printer => derived!("printer", "printer", 22.0),
            Icon::Globe => derived!("globe", "globe", 22.0),
        }
    }

    /// Draws the icon centred in `rect`, as large as fits, in `color`. Its corner sits on
    /// the pixel grid and it is rendered at its size in physical pixels, so nothing is
    /// resampled; its lines are [`STROKE`] points wide whatever its size.
    pub fn paint(self, painter: &Painter, rect: Rect, color: Color32) {
        self.paint_stroked(painter, rect, color, STROKE);
    }

    /// Draws it as [`paint`](Self::paint) does, its lines `stroke` points wide: the cursors'
    /// well's chosen cursor at [`STROKE_HEAVY`]. The icons that keep their own box keep
    /// their own stroke.
    pub fn paint_stroked(self, painter: &Painter, rect: Rect, color: Color32, stroke: f32) {
        let ppp = painter.pixels_per_point();
        let pixels = (rect.width().min(rect.height()) * ppp).round().max(1.0) as u32;
        let side = pixels as f32 / ppp;
        let Some(texture) = texture(painter.ctx(), self, pixels, side, stroke) else {
            return;
        };
        let min = (rect.center() - vec2(side, side) / 2.0).round_to_pixels(ppp);
        // The texture holds the overhang too, at the icon's own scale: drawn 1:1, its square
        // lands where it would without one, the rest past its end and bottom edges.
        let [w, h] = texture.resolution();
        let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
        painter.image(
            texture.id(),
            Rect::from_min_size(min, vec2(w as f32, h as f32) / ppp),
            uv,
            color,
        );
    }

    /// The icon in white as straight RGBA, `pixels` square, row by row from the top, for
    /// one drawn `points` wide, its lines [`STROKE`] points wide: for a toolkit that tints
    /// it itself by its alpha, as AppKit tints a native menu item's template image with
    /// its words, an overhang in the square (`menu_pixmap`). None
    /// where its file cannot be read.
    pub fn rgba(self, pixels: u32, points: f32) -> Option<Vec<u8>> {
        let pixmap = menu_pixmap(self, pixels, STROKE * pixels as f32 / points, "#FFFFFF")?;
        let image =
            ColorImage::from_rgba_premultiplied([pixels as usize, pixels as usize], pixmap.data());
        Some(
            (image.pixels().iter())
                .flat_map(|pixel| pixel.to_srgba_unmultiplied())
                .collect(),
        )
    }
}

/// The width of every icon's lines, in points, whatever size it is drawn at: Lucide's
/// `absoluteStrokeWidth`, set as each icon is rendered, so a 10-point chevron is as heavy
/// as a 22-point tab. The app's icon, its caret and Windows' caption buttons keep their own.
pub const STROKE: f32 = 1.25;

/// The chosen cursor's lines in the cursors' well, a quarter heavier than [`STROKE`], as
/// decision 104's 2 points to an outline's 1.6 (`docs/cursors.md`, The well).
pub const STROKE_HEAVY: f32 = STROKE * 1.25;

/// How far a picker cursor's mark reaches past its icon's box, in its 24 units: the mark's
/// lines end at about 26.5 at the end edge, and their round caps, half the line (a unit and
/// a bit at the heavy stroke) beyond, fit in the 4. The mark stays above the box's bottom,
/// where the square texture's extra rows stay clear.
const MARK_OVERHANG: f32 = 4.0;

/// An icon's file and how it is drawn (`Icon::file`).
struct File {
    name: &'static str,
    size: f32,
    source: &'static str,
    lucide: Option<&'static str>,
    /// How far its drawing may reach past its box's end and bottom edges, in units of the box.
    overhang: f32,
}

/// Textures kept for the session by `K`, made at the display transform's generation, so
/// that they are made again once it changes (`display_generation`).
#[derive(Clone)]
struct Kept<K> {
    generation: u64,
    textures: HashMap<K, TextureHandle>,
}

impl<K> Default for Kept<K> {
    fn default() -> Self {
        Kept {
            generation: 0,
            textures: HashMap::new(),
        }
    }
}

impl<K: Clone + Eq + std::hash::Hash + Send + Sync + 'static> Kept<K> {
    /// The texture kept in `ctx` under `id` for `key`, none where it was made at another
    /// generation, which leaves none kept.
    fn get(ctx: &egui::Context, id: Id, key: &K) -> Option<TextureHandle> {
        let generation = crate::display_generation(ctx);
        ctx.data_mut(|d| {
            let kept = d.get_temp_mut_or_default::<Kept<K>>(id);
            if kept.generation != generation {
                *kept = Kept {
                    generation,
                    textures: HashMap::new(),
                };
            }
            kept.textures.get(key).cloned()
        })
    }

    fn insert(ctx: &egui::Context, id: Id, key: K, texture: TextureHandle) {
        ctx.data_mut(|d| {
            let kept = d.get_temp_mut_or_default::<Kept<K>>(id);
            kept.textures.insert(key, texture);
        });
    }
}

/// Rendered icons, by icon, size in pixels, size in points and stroke in points.
type Cache = Kept<(Icon, u32, u32, u32)>;

fn texture(
    ctx: &egui::Context,
    icon: Icon,
    pixels: u32,
    points: f32,
    stroke: f32,
) -> Option<TextureHandle> {
    let id = Id::unique("apertrust-ui icons");
    let key = (icon, pixels, points.to_bits(), stroke.to_bits());
    if let Some(texture) = Cache::get(ctx, id, &key) {
        return Some(texture);
    }
    let image = render_stroked(icon, pixels, points, stroke)?;
    let texture = ctx.load_texture(
        format!("icon {} {pixels}px", icon.name()),
        image,
        TextureOptions::LINEAR,
    );
    Cache::insert(ctx, id, key, texture.clone());
    Some(texture)
}

/// Renders the icon in white at `pixels` × `pixels`, to be drawn `points` wide, its lines
/// [`STROKE`] points wide; drawing it tints the white.
#[cfg(test)]
fn render(icon: Icon, pixels: u32, points: f32) -> Option<ColorImage> {
    render_stroked(icon, pixels, points, STROKE)
}

/// Renders it as `render` does, its lines `stroke` points wide. An icon that reaches past its
/// box is rendered into a larger square, at the scale of one that doesn't, so its box
/// is where it would be without the overhang: `pixels` plus the overhang's, rounded up.
fn render_stroked(icon: Icon, pixels: u32, points: f32, stroke: f32) -> Option<ColorImage> {
    let tree = stroked_tree(icon, "#FFFFFF", stroke * 24.0 / points)?;
    let overhang = (pixels as f32 * icon.overhang() / 24.0).ceil() as u32;
    let side = pixels + overhang;
    let pixmap = render_pixmap_at(&tree, side, side, pixels as f32 / tree.size().width())?;
    Some(ColorImage::from_rgba_premultiplied(
        [side as usize, side as usize],
        pixmap.data(),
    ))
}

/// Renders the icon in `colour`, an SVG colour, into a new premultiplied pixmap `pixels`
/// square, its lines `stroke` pixels wide: a pointer's badge ([`crate::pointer`]), drawn
/// as [`badge_tree`] places it.
pub(crate) fn stroked_pixmap(
    icon: Icon,
    pixels: u32,
    stroke: f32,
    outline: f32,
    colour: &str,
) -> Option<tiny_skia::Pixmap> {
    let (tree, transform) = badge_tree(icon, pixels, stroke, outline, colour)?;
    let mut pixmap = tiny_skia::Pixmap::new(pixels, pixels)?;
    resvg::render(&tree, transform, &mut pixmap.as_mut());
    Some(pixmap)
}

/// Renders the icon in `colour`, an SVG colour, into a new premultiplied pixmap `pixels`
/// square, its lines `stroke` pixels wide: a native menu's image ([`Icon::rgba`]). It has no
/// room past its square, so an icon that reaches past its box is drawn smaller, its box and
/// its overhang together in the square.
fn menu_pixmap(icon: Icon, pixels: u32, stroke: f32, colour: &str) -> Option<tiny_skia::Pixmap> {
    let units = 24.0 + icon.overhang();
    let tree = stroked_tree(icon, colour, stroke * units / pixels as f32)?;
    if icon.overhang() == 0.0 {
        return render_pixmap(&tree, pixels, pixels);
    }
    render_pixmap_at(&tree, pixels, pixels, pixels as f32 / units)
}

/// The badge's tree, its lines `stroke` pixels wide, and where it is drawn in its `pixels`
/// square. A badge has no room past its square, so the icon is drawn as large as its lines
/// fit, centred, with half of `outline`, the badge's widest stroke, to spare all round:
/// every pass, drawn with the same `outline`, lands on the others, and the outline's ink,
/// its round caps included, stays in the square, a mark past the icon's box too.
fn badge_tree(
    icon: Icon,
    pixels: u32,
    stroke: f32,
    outline: f32,
    colour: &str,
) -> Option<(usvg::Tree, tiny_skia::Transform)> {
    // The lines' extent, their centres, whatever their width.
    let lines = stroked_tree(icon, colour, 2.0)?.root().abs_bounding_box()?;
    let side = pixels as f32;
    let scale = Some((side - outline) / lines.width().max(lines.height()))
        .filter(|scale| scale.is_finite() && *scale > 0.0)?;
    let at = |min: f32, len: f32| (side - len * scale) / 2.0 - min * scale;
    let tree = stroked_tree(icon, colour, stroke / scale)?;
    let transform = tiny_skia::Transform::from_row(
        scale,
        0.0,
        0.0,
        scale,
        at(lines.x(), lines.width()),
        at(lines.y(), lines.height()),
    );
    Some((tree, transform))
}

/// The icon's file in `colour`, its lines `units` of its 24-unit grid wide, but for one that
/// keeps its own stroke.
fn stroked_tree(icon: Icon, colour: &str, units: f32) -> Option<usvg::Tree> {
    let mut source = icon.source().replace("currentColor", colour);
    if !icon.keeps_its_box() {
        // Every file of Lucide's grid sets its 2-unit stroke once, on the <svg> element.
        source = source.replace(r#"stroke-width="2""#, &format!(r#"stroke-width="{units}""#));
        // A picker cursor's mask cuts its gap with a stroke 3 times the line's, a gap as wide
        // as the line each side of the mark, whatever the line.
        source = source.replace(
            r#"stroke-width="6""#,
            &format!(r#"stroke-width="{}""#, units * 3.0),
        );
    }
    usvg::Tree::from_str(
        &source,
        &usvg::Options::default(),
        &usvg::Resolvers::default(),
    )
    .ok()
}

/// Renders `tree` into `width` × `height` pixels, as large as fits in its proportions.
fn rasterise(tree: &usvg::Tree, width: u32, height: u32) -> Option<ColorImage> {
    let pixmap = render_pixmap(tree, width, height)?;
    Some(ColorImage::from_rgba_premultiplied(
        [width as usize, height as usize],
        pixmap.data(),
    ))
}

/// Renders `tree` into a new premultiplied pixmap of `width` × `height` pixels, as large as
/// fits in its proportions; the pointers' art uses it too ([`crate::pointer`]).
pub(crate) fn render_pixmap(
    tree: &usvg::Tree,
    width: u32,
    height: u32,
) -> Option<tiny_skia::Pixmap> {
    let size = tree.size();
    let scale = (width as f32 / size.width()).min(height as f32 / size.height());
    render_pixmap_at(tree, width, height, scale)
}

/// Renders `tree` into a new premultiplied pixmap of `width` × `height` pixels, `scale` pixels
/// to a unit; what falls outside the tree's box is drawn where the pixmap holds it.
fn render_pixmap_at(
    tree: &usvg::Tree,
    width: u32,
    height: u32,
    scale: f32,
) -> Option<tiny_skia::Pixmap> {
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    Some(pixmap)
}

/// An SVG drawn in its own colours, never tinted: the app's full logo, whose files the app
/// compiles in. Rendered with resvg at the exact pixel size it is drawn at and cached, as
/// the icons are, so it stays sharp at any scale.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Picture {
    /// Its name in code, for the cache; never shown to users.
    name: &'static str,
    /// The SVG file's text.
    source: &'static str,
}

impl Picture {
    pub const fn new(name: &'static str, source: &'static str) -> Self {
        Picture { name, source }
    }

    /// Draws it `width` points wide, as tall as its proportions make it, its corner on the
    /// pixel grid; screen readers hear it as an image named `label`, which is translated.
    pub fn show(self, ui: &mut Ui, width: f32, label: &str) -> Response {
        let ppp = ui.ctx().pixels_per_point();
        let pixels = (width * ppp).round().max(1.0) as u32;
        let texture = self.texture(ui.ctx(), pixels);
        let [w, h] = texture
            .as_ref()
            .map_or([pixels as usize, 0], |t| t.resolution());
        let (rect, response) =
            ui.allocate_exact_size(vec2(w as f32, h as f32) / ppp, Sense::hover());
        if let Some(texture) = texture
            && ui.is_rect_visible(rect)
        {
            let rect = Rect::from_min_size(rect.min.round_to_pixels(ppp), rect.size());
            let uv = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
            ui.painter().image(texture.id(), rect, uv, Color32::WHITE);
        }
        response.widget_info(|| WidgetInfo::labeled(Role::Image, true, label));
        response
    }

    /// The picture rendered `pixels` wide, from the cache or rendered now; None when its
    /// file can't be read.
    fn texture(self, ctx: &egui::Context, pixels: u32) -> Option<TextureHandle> {
        let id = Id::unique("apertrust-ui pictures");
        let key = (self.name, pixels);
        let cached = PictureCache::get(ctx, id, &key);
        if cached.is_some() {
            return cached;
        }
        let tree = usvg::Tree::from_str(
            self.source,
            &usvg::Options::default(),
            &usvg::Resolvers::default(),
        )
        .ok()?;
        let size = tree.size();
        let height = (pixels as f32 * size.height() / size.width())
            .round()
            .max(1.0) as u32;
        let image = rasterise(&tree, pixels, height)?;
        let texture = ctx.load_texture(
            format!("picture {} {pixels}px", self.name),
            image,
            TextureOptions::LINEAR,
        );
        PictureCache::insert(ctx, id, key, texture.clone());
        Some(texture)
    }
}

/// Rendered pictures, by name and width in pixels.
type PictureCache = Kept<(&'static str, u32)>;

#[cfg(test)]
mod tests;
