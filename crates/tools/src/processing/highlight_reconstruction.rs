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

//! Highlight Reconstruction (`docs/tools/highlight-reconstruction.md`): darktable's
//! highlight reconstruction as the user edits with it, in the first pass (decision 2):
//! darktable's page, every control in `gui_init`'s order under its labels, each shown for
//! the methods darktable shows it for (`gui_changed`). It has no tabs, groups or presets of
//! its own, and works on the background only, as the whole raw stage does.
//!
//! - **Method** lists darktable's methods for a Bayer raw, in its order (`reload_defaults`):
//!   inpaint opposed, ported and the default, then reconstruct in LCh, clip highlights,
//!   segmentation based and guided laplacians, which are not ported, so they are drawn
//!   disabled and refused. It lists them on every photo for now, an interim until
//!   this tool implements `ProcessingTool::options` (decision 30): then each photo lists darktable's own,
//!   clip highlights alone and the default on an image that is not a raw or a four-colour
//!   sensor's raw, and a stored method the photo lacks binds as darktable's `gui_changed`
//!   rewrites it (`docs/tools/highlight-reconstruction.md`, Controls).
//! - **Clipping threshold,** 0 to 2 with darktable's three decimals: where clipping starts,
//!   as a fraction of each colour's white point.
//! - **With segmentation based:** Combine, Candidating and Rebuild, and with a rebuild
//!   mode Strength and Noise level; **with guided laplacians:** Noise level, Iterations,
//!   Inpaint a flat colour and Diameter of reconstruction. Their methods are not ported, so
//!   these controls are not either (`Control::unported`): they take only darktable's
//!   defaults, and their rows never show, as their methods cannot be chosen. Their
//!   parameters come with their methods (decision 51): the operation's schema holds only
//!   the method and the threshold, which the tool owns.
//!
//! It drives `highlights`, which every raw runs, so the threshold starts at the
//! operation's default for the photo (rule 4 of `docs/tools/README.md`, decision 21),
//! the lower of 1 and the raw's linear response limit, as darktable's `reload_defaults`
//! has it, and the binding sets it only while the control is off it. darktable's showmask
//! buttons beside Clipping threshold, Combine, Candidating and Strength wait for the
//! renderer's quad (`docs/tools/highlight-reconstruction.md`, Gaps).
//!
//! A change runs demosaic again, as every raw-stage control does (decision 12).

use apertrust_plugin::{ImageContext, Value};

use crate::about::{Facts, Line, Purpose};
use crate::definition::{
    ChoiceStyle, Control, ControlKind, ProcessingDefinition, Reset, Row, Slider, Tab,
    ToolDefinition, Unit,
};
use crate::{Base, ControlValue, Controls, Owned, ProcessingTool, Setting, ToolValues};

pub struct HighlightReconstruction;

/// The operation it drives.
const HIGHLIGHTS: &str = "highlights";

/// The method's option ids, each its label's words, in the order darktable lists them for a
/// Bayer raw: from inpaint opposed to guided laplacians in its enum's declaration order.
/// darktable lists reconstruct colour, its enum's last, for no sensor.
pub const METHODS: [&str; 5] = [
    "inpaint_opposed",
    "reconstruct_in_lch",
    "clip_highlights",
    "segmentation_based",
    "guided_laplacians",
];

/// The clipping threshold.
pub const CLIP: &str = "clipping_threshold";

/// The operation's parameter the threshold binds, darktable's.
const CLIP_PARAM: &str = "clip";

/// The operation's parameter the method binds.
const MODE_PARAM: &str = "mode";

/// darktable's rebuild modes, in its enum's declaration order.
const REBUILDS: [&str; 7] = [
    "off",
    "generic",
    "flat_generic",
    "small_segments",
    "large_segments",
    "flat_small_segments",
    "flat_large_segments",
];

/// darktable's diameters of reconstruction, 2 to 4096 px, one per wavelet scale.
const DIAMETERS: [&str; 12] = [
    "px_2", "px_4", "px_8", "px_16", "px_32", "px_64", "px_128", "px_256", "px_512", "px_1024",
    "px_2048", "px_4096",
];

/// A choice of a method not ported, which takes only darktable's default.
const fn unported_choice(
    id: &'static str,
    options: &'static [&'static str],
    default: u32,
) -> Control {
    Control {
        id,
        kind: ControlKind::Choice {
            options,
            default,
            unported: &[],
        },
        unit: None,
        unported: true,
    }
}

/// The controls in `gui_init`'s order, darktable's parameter names, ranges in the units
/// its sliders show and defaults: a percentage is the parameter times 100, as darktable's
/// `"%"` format shows a factor whose hard maximum is within ±10. Each step is what
/// darktable's slider steps by, `dt_bauhaus_slider_get_step` over its range, since
/// `gui_init` sets none, and what a key steps by here. A control of a method not ported
/// is `unported`.
static CONTROLS: [Control; 10] = [
    Control {
        id: "method",
        kind: ControlKind::Choice {
            options: &METHODS,
            default: 0,
            unported: &[
                "reconstruct_in_lch",
                "clip_highlights",
                "segmentation_based",
                "guided_laplacians",
            ],
        },
        unit: None,
        unported: false,
    },
    // 0 to 2, the photo's default (`defaults`); darktable steps it by 0.01.
    Control::number(CLIP, (0.0, 2.0), 0.01, 1.0, None),
    // 0 to 8, shown with no decimals; darktable steps it by 0.1.
    Control::number("combine", (0.0, 8.0), 0.1, 2.0, None).unported(),
    // 0 % to 100 %, darktable's 40 %; darktable steps it by 1 %.
    Control::number("candidating", (0.0, 100.0), 1.0, 40.0, Some(Unit::Percent)).unported(),
    unported_choice("rebuild", &REBUILDS, 0),
    Control::number("strength", (0.0, 100.0), 1.0, 0.0, Some(Unit::Percent)).unported(),
    // 0 to 0.5 with three decimals; darktable steps it by 0.005.
    Control::number("noise_level", (0.0, 0.5), 0.005, 0.0, None).unported(),
    // A whole number, 1 to 256, darktable's 30.
    Control::number("iterations", (1.0, 256.0), 1.0, 30.0, None).unported(),
    Control::number(
        "inpaint_flat_colour",
        (0.0, 100.0),
        1.0,
        0.0,
        Some(Unit::Percent),
    )
    .unported(),
    // darktable's 128 px (slow).
    unported_choice("diameter_of_reconstruction", &DIAMETERS, 6),
];

/// A slider with no decimals.
const fn whole(control: &'static str) -> Row {
    Row::Slider(Slider::new(control).decimals(0))
}

/// Noise level's row: darktable's three digits.
const NOISE_LEVEL: Row = Row::Slider(Slider::new("noise_level").decimals(3));

static DEFINITION: ProcessingDefinition = ProcessingDefinition {
    tool: ToolDefinition {
        id: "highlight_reconstruction",
        tabs: &[Tab {
            id: None,
            rows: &[
                Row::Choice {
                    control: "method",
                    style: ChoiceStyle::List,
                    end: &[],
                },
                // `dt_bauhaus_slider_set_digits(g->clip, 3)`: "1.000".
                Row::Slider(Slider::new(CLIP).decimals(3)),
                // `gui_changed`: segmentation based shows combine, candidating and rebuild,
                // and a rebuild mode strength and noise level.
                Row::When {
                    control: "method",
                    is: &["segmentation_based"],
                    rows: &[
                        whole("combine"),
                        whole("candidating"),
                        Row::Choice {
                            control: "rebuild",
                            style: ChoiceStyle::List,
                            end: &[],
                        },
                        Row::When {
                            control: "rebuild",
                            is: &[
                                "generic",
                                "flat_generic",
                                "small_segments",
                                "large_segments",
                                "flat_small_segments",
                                "flat_large_segments",
                            ],
                            rows: &[whole("strength"), NOISE_LEVEL],
                        },
                    ],
                },
                // Guided laplacians, on a Bayer raw, shows noise level, iterations, a flat
                // colour and the diameter.
                Row::When {
                    control: "method",
                    is: &["guided_laplacians"],
                    rows: &[
                        NOISE_LEVEL,
                        whole("iterations"),
                        whole("inpaint_flat_colour"),
                        Row::Choice {
                            control: "diameter_of_reconstruction",
                            style: ChoiceStyle::List,
                            end: &[],
                        },
                    ],
                },
            ],
        }],
        before: &[],
        after: &[],
        main_controls: &[],
        reset: Reset::Tool,
        presets: true,
        open_at_first: false,
        menus: &[],
        header: &[],
        toolbar: &[],
        cursors: &[],
        well: &[],
        shortcuts: &[],
        lives: crate::Lives::ToolsPanel,
    },
    version: 1,
    layers: false,
    auto_adjust: None,
    auto_adjust_excludes: &[],
    switched: false,
    always_on: false,
    reads_stage: false,
    controls: &CONTROLS,
    preset_rows: &[],
    views: &[],
    pickers: &[],
    // darktable's `description()` in src/iop/highlights.c at the reference release.
    facts: Some(Facts {
        purpose: Purpose::Corrective,
        input: Line::LinearRawSceneReferred,
        process: Line::ReconstructionRaw,
        output: Line::LinearRawSceneReferred,
    }),
    // src/iop/highlights.c's flags: neither `IOP_FLAGS_UNSAFE_COPY` nor `_INCLUDE_IN_STYLES`.
    copy_safe: true,
    in_styles: false,
    publishes: &[],
    adjust: &[],
    followed: &[],
    kept: &[],
    mapping: &[],
    follows_actions: &[],
    show_as: &[],
    readouts: &[],
};

/// Every parameter of `highlights`, the method and the threshold: the tool is
/// darktable's and owns them all.
static OWNS: [Owned; 2] = [
    Owned::new(HIGHLIGHTS, MODE_PARAM),
    Owned::new(HIGHLIGHTS, CLIP_PARAM),
];

impl ProcessingTool for HighlightReconstruction {
    fn definition(&self) -> &'static ProcessingDefinition {
        &DEFINITION
    }

    /// The definition's, but the threshold is the photo's ([`threshold`]), the
    /// operation's default for it.
    fn defaults(&self, image: &ImageContext, _base: &Base) -> Controls {
        let mut defaults = DEFINITION.defaults();
        defaults.set(CLIP, ControlValue::Number(threshold(image)));
        defaults
    }

    fn owns(&self) -> &'static [Owned] {
        &OWNS
    }

    /// Every control changes nothing on an image that is not a colour raw: one that is
    /// not a raw runs no raw stage, and on a monochrome raw darktable shows its "not
    /// applicable" page in place of the controls (`reload_defaults`, `gui_init`). Neither
    /// depends on the tool's values. The controls not ported are unavailable
    /// everywhere, as the session reports every such control. A raw with no colour filter
    /// array is read as monochrome; a linear raw has none either, so the image context
    /// must tell the two apart before `ProcessingTool::options` lists a linear raw's two
    /// methods.
    fn available(&self, _: &str, _: &Controls, image: &ImageContext) -> bool {
        image
            .camera
            .as_ref()
            .is_some_and(|camera| camera.cfa.is_some())
    }

    /// The threshold off its default for the photo sets `clip`, as it is. The method
    /// takes only inpaint opposed, its default, and the other controls only darktable's
    /// defaults, with no parameter yet, so nothing else is set.
    fn bind(&self, values: &ToolValues, _image: &ImageContext, _base: &Base) -> Vec<Setting> {
        values
            .number(CLIP)
            .map(|clip| Setting::new(HIGHLIGHTS, CLIP_PARAM, Value::Float(clip)))
            .into_iter()
            .collect()
    }
}

/// The photo's clipping threshold, as the highlights operation's defaults take it
/// (darktable's `reload_defaults`): the lower of 1 and the raw's linear response limit,
/// where the sensor stops responding linearly, a DNG's LinearResponseLimit, at least 0; 1
/// for an image that is not a raw or a limit that is not finite. This crate cannot call
/// the operation's own, so it is restated here; the tool's tests check the two agree.
pub fn threshold(image: &ImageContext) -> f32 {
    match &image.camera {
        Some(camera) if camera.linear_response_limit.is_finite() => {
            camera.linear_response_limit.clamp(0.0, 1.0)
        }
        _ => 1.0,
    }
}

#[cfg(test)]
mod tests;
