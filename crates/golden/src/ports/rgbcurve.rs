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

//! darktable's `rgbcurve` parameters, as the golden cases' sidecars store them, as the
//! inputs of Apertrust's kernel or plan.

use anyhow::Result;
use apertrust_color::WorkingProfile;
use apertrust_operations::rgbcurve::{self, RgbCurve, Slot, SlotKind};
use apertrust_plugin::darktable::DarktableParams;
use apertrust_plugin::{Operation, ParamValues};

use super::KernelInputs;
use crate::cases::Case;
use crate::xmp::{ModuleParams, instance_params, module_params};

/// The sidecar's active rgbcurve entry's settings, read through the operation's decoder
/// ([`decoded`]).
fn rgbcurve_settings(xmp: &str) -> Result<rgbcurve::Settings> {
    let values = decoded(module_params(xmp, "rgbcurve")?)?;
    Ok(rgbcurve::settings(&RgbCurve.schema().resolve(&values)?))
}

/// The schema's values of one rgbcurve entry, read through the operation's decoder of
/// darktable's parameters (decision 51).
fn decoded(params: ModuleParams) -> Result<ParamValues> {
    Ok(RgbCurve.darktable_params(&DarktableParams {
        version: params.version,
        bytes: params.bytes,
    })?)
}

/// The schema values of each rgbcurve instance of a case whose sidecar holds several
/// (decision 140), in their numbers' order, as the engine plans them one after another;
/// `None` for a case of one instance, which runs as the kernel.
pub(super) fn rgbcurve_instances(case: &Case) -> Result<Option<Vec<ParamValues>>> {
    let instances = instance_params(case.xmp, "rgbcurve")?;
    if instances.len() < 2 {
        return Ok(None);
    }
    instances
        .into_iter()
        .map(decoded)
        .collect::<Result<_>>()
        .map(Some)
}

/// The gradient slots an rgbcurve case checks, and their names: a knot's x, y or tangent
/// ("R4 y" is the red curve's knot 4), or a curve's end value or power. Each is a value
/// the case's pixels reach: a knot inside their range, and an end the brightest of them
/// pass.
pub(super) struct RgbCurveGradient {
    case: &'static str,
    pub(super) names: [&'static str; 4],
    slots: [Slot; 4],
}

const fn slot(curve: usize, node: usize, kind: SlotKind) -> Slot {
    Slot { curve, node, kind }
}

/// For the linked cases: the red curve's knots 2 and 3, linear values 0.18 and 0.28,
/// uncompensated; compensated, knots 4 and 5 at 0.12 and 0.27.
const LINKED: [Slot; 4] = [
    slot(0, 2, SlotKind::Y),
    slot(0, 3, SlotKind::Tangent),
    slot(0, 3, SlotKind::X),
    slot(0, 0, SlotKind::EndPower),
];

const LINKED_NAMES: [&str; 4] = ["R2 y", "R3 tangent", "R3 x", "R end power"];

const LINKED_COMPENSATED: [Slot; 4] = [
    slot(0, 4, SlotKind::Y),
    slot(0, 5, SlotKind::Tangent),
    slot(0, 4, SlotKind::X),
    slot(0, 0, SlotKind::EndPower),
];

const LINKED_COMPENSATED_NAMES: [&str; 4] = ["R4 y", "R5 tangent", "R4 x", "R end power"];

static RGBCURVE_GRADIENTS: &[RgbCurveGradient] = &[
    RgbCurveGradient {
        case: "rgbcurve",
        names: ["R4 y", "G2 tangent", "B2 x", "G end power"],
        slots: [
            slot(0, 4, SlotKind::Y),
            slot(1, 2, SlotKind::Tangent),
            slot(2, 2, SlotKind::X),
            slot(1, 0, SlotKind::EndPower),
        ],
    },
    RgbCurveGradient {
        case: "rgbcurve-independent",
        names: ["R2 y", "G1 tangent", "B1 x", "B end value"],
        slots: [
            slot(0, 2, SlotKind::Y),
            slot(1, 1, SlotKind::Tangent),
            slot(2, 1, SlotKind::X),
            slot(2, 0, SlotKind::EndValue),
        ],
    },
    RgbCurveGradient {
        case: "rgbcurve-luminance",
        names: LINKED_COMPENSATED_NAMES,
        slots: LINKED_COMPENSATED,
    },
    RgbCurveGradient {
        case: "rgbcurve-none",
        names: LINKED_NAMES,
        slots: LINKED,
    },
    RgbCurveGradient {
        case: "rgbcurve-max",
        names: LINKED_COMPENSATED_NAMES,
        slots: LINKED_COMPENSATED,
    },
    RgbCurveGradient {
        case: "rgbcurve-average",
        names: LINKED_NAMES,
        slots: LINKED,
    },
    RgbCurveGradient {
        case: "rgbcurve-sum",
        names: LINKED_COMPENSATED_NAMES,
        slots: LINKED_COMPENSATED,
    },
    RgbCurveGradient {
        case: "rgbcurve-norm",
        names: LINKED_NAMES,
        slots: LINKED,
    },
    RgbCurveGradient {
        case: "rgbcurve-power",
        names: LINKED_COMPENSATED_NAMES,
        slots: LINKED_COMPENSATED,
    },
    RgbCurveGradient {
        case: "curves-luma",
        names: ["R2 y", "R3 tangent", "R1 x", "R end power"],
        slots: [
            slot(0, 2, SlotKind::Y),
            slot(0, 3, SlotKind::Tangent),
            slot(0, 1, SlotKind::X),
            slot(0, 0, SlotKind::EndPower),
        ],
    },
    RgbCurveGradient {
        // AgX's output stays below the last node, so a knot's y in place of the end.
        case: "curves-final-tones",
        names: ["R2 y", "R3 tangent", "R1 x", "R3 y"],
        slots: [
            slot(0, 2, SlotKind::Y),
            slot(0, 3, SlotKind::Tangent),
            slot(0, 1, SlotKind::X),
            slot(0, 3, SlotKind::Y),
        ],
    },
    RgbCurveGradient {
        case: "curves-rgb",
        names: ["R1 y", "R2 tangent", "R2 x", "R end power"],
        slots: [
            slot(0, 1, SlotKind::Y),
            slot(0, 2, SlotKind::Tangent),
            slot(0, 2, SlotKind::X),
            slot(0, 0, SlotKind::EndPower),
        ],
    },
    RgbCurveGradient {
        case: "curves-channels",
        names: ["R1 y", "G1 tangent", "B1 x", "B end value"],
        slots: [
            slot(0, 1, SlotKind::Y),
            slot(1, 1, SlotKind::Tangent),
            slot(2, 1, SlotKind::X),
            slot(2, 0, SlotKind::EndValue),
        ],
    },
];

pub(super) fn rgbcurve_gradient(case: &Case) -> Option<&'static RgbCurveGradient> {
    RGBCURVE_GRADIENTS
        .iter()
        .find(|gradient| gradient.case == case.name)
}

pub(super) fn rgbcurve_prepare(case: &Case) -> Result<rgbcurve::Prepared> {
    // The references are rendered in darktable's default working space.
    let mut prepared = rgbcurve::prepare(
        &rgbcurve_settings(case.xmp)?,
        &WorkingProfile::linear_rec2020(),
    )?;
    if let Some(gradient) = rgbcurve_gradient(case) {
        prepared.gradient = gradient.slots;
    }
    Ok(prepared)
}

pub(super) fn rgbcurve_inputs(prepared: &rgbcurve::Prepared) -> KernelInputs {
    KernelInputs {
        params: prepared.params(),
        tables: vec![prepared.knots()],
    }
}

#[cfg(test)]
mod tests {
    use apertrust_operations::rgbcurve::{Interpolation, Mode, Norm};

    use apertrust_operations::OPERATIONS;
    use apertrust_tools::ProcessingTool as _;
    use apertrust_tools::check;
    use apertrust_tools::mapping::Params;
    use apertrust_tools::processing::curves::{Curves, read_by_setup};

    use super::*;
    use crate::cases;
    use crate::ports::{gradient_parameters, kernel_inputs, perturbed_inputs};

    #[test]
    fn rgbcurve_test_0060_reads_as_darktable_stores_it() {
        let settings = rgbcurve_settings(cases::find("rgbcurve").unwrap().xmp).unwrap();
        assert_eq!(settings.mode, Mode::Independent);
        assert!(settings.compensate_middle_grey);
        assert_eq!(settings.preserve_colors, Norm::Luminance);
        let counts = settings.curves.each_ref().map(|curve| curve.nodes.len());
        assert_eq!(counts, [9, 5, 5]);
        for curve in &settings.curves {
            assert_eq!(curve.interpolation, Interpolation::MonotoneHermite);
        }
        let first = settings.curves[0].nodes[0];
        assert!(
            (first.x - 0.056114).abs() < 1e-6 && first.y == 0.0,
            "{first:?}"
        );
        assert_eq!(
            settings.curves[2].nodes[4],
            rgbcurve::Node { x: 1.0, y: 1.0 }
        );
    }

    #[test]
    fn every_rgbcurve_case_has_kernel_inputs_and_gradient_slots() {
        for case in cases::CASES
            .iter()
            .filter(|case| case.operation == "rgbcurve")
            .filter(|case| rgbcurve_instances(case).unwrap().is_none())
        {
            let inputs = kernel_inputs(case).unwrap().unwrap();
            assert_eq!(inputs.params.len(), rgbcurve::PARAMS_SIZE, "{}", case.name);
            assert_eq!(gradient_parameters(case).len(), 4, "{}", case.name);
            // Every slot names a knot the case's curve has.
            let prepared = rgbcurve_prepare(case).unwrap();
            for slot in prepared.gradient {
                assert!(
                    slot.node < prepared.curves[slot.curve].knots.len(),
                    "{}",
                    case.name
                );
            }
        }
    }

    /// The two-instance case's instances are its sidecar's, in `multi_priority` order,
    /// each the operation's settings again: the luminance-linked curve, then the
    /// independent ones.
    #[test]
    fn the_instances_case_reads_each_instance_as_its_schema_values() {
        let case = cases::find("rgbcurve-instances").unwrap();
        let instances = rgbcurve_instances(case).unwrap().unwrap();
        let settings: Vec<_> = (instances.iter())
            .map(|values| {
                let resolved = rgbcurve::RgbCurve.schema().resolve(values).unwrap();
                rgbcurve::settings(&resolved)
            })
            .collect();
        let expected = [
            rgbcurve_settings(cases::find("rgbcurve-luminance").unwrap().xmp).unwrap(),
            rgbcurve_settings(cases::find("rgbcurve").unwrap().xmp).unwrap(),
        ];
        assert_eq!(settings, expected);
        let several = [case.name, "curves-tabs"];
        for case in cases::CASES.iter().filter(|c| !several.contains(&c.name)) {
            assert!(rgbcurve_instances(case).unwrap().is_none(), "{}", case.name);
        }
    }

    /// Each Curves case's instances are what Curves sets up for its tabs: each comes back
    /// from Curves' `unbind` then `bind` (decision 51), so the case's ΔE is Curves'.
    #[test]
    fn each_curves_case_is_what_curves_binds() {
        let image = apertrust_tools::testing::image();
        let reads = |_: &str, param: &str, stored: &ParamValues| read_by_setup(param, stored);
        for name in [
            "curves-luma",
            "curves-rgb",
            "curves-channels",
            "curves-tabs",
            "curves-final-tones",
        ] {
            let case = cases::find(name).unwrap();
            let instances = match rgbcurve_instances(case).unwrap() {
                Some(instances) => instances,
                None => vec![decoded(module_params(case.xmp, "rgbcurve").unwrap()).unwrap()],
            };
            let mut params = Params::new();
            let mut tabs = Vec::new();
            for values in instances {
                let instance = Curves.instance_of("rgbcurve", &values);
                tabs.push(instance);
                params.set("rgbcurve", instance, values);
            }
            let expected: &[u32] = match name {
                "curves-luma" | "curves-final-tones" => &[0],
                "curves-rgb" => &[1],
                "curves-channels" => &[2],
                _ => &[0, 1, 2],
            };
            assert_eq!(tabs, expected, "{name}");
            let problems = check::round_trip(&Curves, OPERATIONS, &params, &image, &reads);
            assert!(problems.is_empty(), "{name}: {problems:#?}");
        }
    }

    #[test]
    fn rgbcurve_perturbs_one_kernel_value() {
        let case = cases::find("rgbcurve").unwrap();
        let base = kernel_inputs(case).unwrap().unwrap();
        for index in 0..4 {
            let moved = perturbed_inputs(case, index, 1e-3).unwrap();
            assert_ne!(moved, base, "slot {index}");
        }
    }
}
