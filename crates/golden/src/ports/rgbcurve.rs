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

use anyhow::{Context, Result, bail, ensure};
use apertrust_color::WorkingProfile;
use apertrust_operations::rgbcurve::{self, Interpolation, Mode, Norm, Slot, SlotKind};

use super::{KernelInputs, words};
use crate::cases::Case;
use crate::xmp::module_params;

/// darktable `dt_iop_rgbcurve_params_t`, version 1, the only one: 516 bytes, the nodes
/// `curve_nodes[3][20]` as (x, y) f32 pairs, then `curve_num_nodes[3]`,
/// `curve_type[3]`, `curve_autoscale`, `compensate_middle_grey` and `preserve_colors`,
/// all i32.
fn rgbcurve_settings(xmp: &str) -> Result<rgbcurve::Settings> {
    let params = module_params(xmp, "rgbcurve")?;
    ensure!(
        params.version == 1,
        "rgbcurve params version {} is not supported",
        params.version
    );
    ensure!(
        params.bytes.len() == 516,
        "rgbcurve v1 params are {} bytes, expected 516",
        params.bytes.len()
    );
    let word = words(&params.bytes);
    let f = |i: usize| f32::from_le_bytes(word[i]);
    let int = |i: usize| i32::from_le_bytes(word[i]);
    let max_nodes = rgbcurve::MAX_NODES;
    let curve = |c: usize| -> Result<rgbcurve::Curve> {
        let count = usize::try_from(int(120 + c))
            .ok()
            .filter(|n| (2..=max_nodes).contains(n))
            .with_context(|| format!("rgbcurve curve {c} has {} nodes", int(120 + c)))?;
        let kind = int(123 + c);
        Ok(rgbcurve::Curve {
            nodes: (0..count)
                .map(|k| {
                    let at = 2 * (c * max_nodes + k);
                    rgbcurve::Node {
                        x: f(at),
                        y: f(at + 1),
                    }
                })
                .collect(),
            interpolation: Interpolation::from_darktable(kind)
                .with_context(|| format!("unknown rgbcurve curve type {kind}"))?,
        })
    };
    let mode = int(126);
    let preserve = int(128);
    Ok(rgbcurve::Settings {
        curves: [curve(0)?, curve(1)?, curve(2)?],
        mode: Mode::from_darktable(mode)
            .with_context(|| format!("unknown rgbcurve autoscale {mode}"))?,
        compensate_middle_grey: match int(127) {
            0 => false,
            1 => true,
            v => bail!("rgbcurve compensate_middle_grey is {v}"),
        },
        preserve_colors: Norm::from_darktable(preserve)
            .with_context(|| format!("unknown rgbcurve preserve colors {preserve}"))?,
    })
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
