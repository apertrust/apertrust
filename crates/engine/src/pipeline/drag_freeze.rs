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

//! A slow slider drag's frozen whole-image results (decision 176; `docs/engine.md`, The
//! live frame in bounded submissions): the passes an operation marks
//! [`Pass::frozen_in_drag`], which must be among its whole-image passes and bind no
//! output ([`refuse_misplaced`]), and in a plan of the frozen layout
//! (`ImageContext::drag_freeze`) the key of their results, [`Frozen`], which holds while
//! only the operation's input changes, as through a drag of a tool before it; the
//! operations a drag's step would freeze, [`freezing`]; and the gesture's choice with
//! decision 132's scale, [`DragChoice`], which the session and `preview --change` make.

use std::hash::{DefaultHasher, Hash, Hasher};

use apertrust_plugin::{ImageDesc, Pass, Resource};

use super::builder::{format_code, hash_passes, whole_image_passes};
use super::{DragCost, Lowering, Pipeline, Plan, PlanError, drag_scale_within, mebibytes};

/// An operation's frozen passes in a plan of the frozen layout, and the key of their
/// results (decision 176): a drag's step skips the passes the operation marks
/// [`Pass::frozen_in_drag`] while its scratch holds this key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Frozen {
    /// What the results depend on but the input: the operation's ID, instance number,
    /// version and scale, its output's size and format, and every pass's entry point,
    /// kind, size, uniforms, tables and bindings, frozen or not. Not the input's key, which
    /// a drag upstream changes at every step, nor the rest of the output's description,
    /// which an operation before it can change at every step without changing the pixels
    /// (the white balance and the `maximum` temperature and colorin set from it), nor the
    /// scratch sizes; no origin either, as the whole-image key has none (decision 15).
    pub key: u64,
}

/// The frozen passes of the operation `id`'s instance `instance` of `version` at `scale`,
/// writing `output` with `passes`, and their key, in a plan of the frozen layout; `None`
/// where no pass is marked [`Pass::frozen_in_drag`].
pub(super) fn frozen(
    (id, version, instance): (&str, u32, u32),
    scale: f32,
    output: &ImageDesc,
    passes: &[Pass],
) -> Option<Frozen> {
    if !passes.iter().any(|pass| pass.frozen_in_drag) {
        return None;
    }
    let mut hasher = DefaultHasher::new();
    (id, version, scale.to_bits(), passes.len()).hash(&mut hasher);
    // As the operation's own key, an instance past the first only (decision 140).
    if instance > 0 {
        instance.hash(&mut hasher);
    }
    let format = format_code(output.format);
    (output.width, output.height, format).hash(&mut hasher);
    hash_passes(passes, &mut hasher);
    Some(Frozen {
        key: hasher.finish(),
    })
}

/// Whether a slow drag's step from `from`, the first of `plan`'s operations the
/// gesture's tool binds, may freeze an operation after it: one marks a pass
/// [`Pass::frozen_in_drag`], as it does in either layout, so the step's plan in the frozen
/// layout is worth making ([`freezing`]).
pub(super) fn may_freeze(plan: &Plan, from: usize) -> bool {
    (plan.operations.iter().skip(from + 1))
        .any(|op| op.passes.iter().any(|pass| pass.frozen_in_drag))
}

/// The operations a slow drag's step would freeze (decision 176, Which drags freeze): of
/// `frozen`, the step's plan in the frozen layout, those after `from`, the first operation
/// the gesture's tool binds, with a frozen key; but, where `zoomed`, none whose whole-image
/// result the detail borrows ([`Plan::lends`]), so the detail never reads a frozen result.
/// As indices into the plan's operations, which `ordinary`, the step's plan in the
/// ordinary layout, shares. None where the frozen layout does not fit `budget`, its extra
/// scratch counted as all scratch is, so that it tiles or passes the budget, said under
/// `-d memory`: decision 132 then chooses from the exact cost.
pub(super) fn freezing(
    ordinary: &Plan,
    frozen: &Plan,
    from: usize,
    budget: u64,
    zoomed: bool,
) -> Vec<usize> {
    let ids = |plan: &Plan| plan.operations.iter().map(|op| op.id).collect::<Vec<_>>();
    if ids(ordinary) != ids(frozen) {
        return Vec::new();
    }
    let freezing: Vec<usize> = (frozen.operations.iter().enumerate())
        .filter(|&(index, op)| {
            index > from && op.frozen.is_some() && !(zoomed && frozen.lends(op).is_some())
        })
        .map(|(index, _)| index)
        .collect();
    let tiles = frozen.tiled.is_some() && ordinary.tiled.is_none();
    let passes = !freezing.is_empty() && frozen.bytes() > budget;
    if may_freeze(ordinary, from) && (tiles || passes) {
        tracing::debug!(
            target: "memory",
            "drag: does not freeze: its frozen layout, {:.0} MiB, {} the {:.0} MiB budget",
            mebibytes(frozen.bytes()),
            if tiles { "tiles within" } else { "passes" },
            mebibytes(budget)
        );
        return Vec::new();
    }
    freezing
}

/// What a slow slider drag's step chooses its gesture's choice with (decisions 132 and
/// 176), the session's at Fit and zoomed, `preview --change`'s at Fit.
#[derive(Debug, Clone, Copy)]
pub struct DragChoice {
    /// Whether the view is zoomed past Fit: the fitted frame beside the detail may freeze
    /// but is never lowered, and no operation whose whole-image result the detail borrows
    /// freezes.
    pub zoomed: bool,
    /// Whether the gesture may freeze: `engine.freeze_slow_drags` on, and the drag no
    /// geometry drag.
    pub freezes: bool,
    /// Whether it may be lowered: `engine.lower_slow_drags` on.
    pub lowers: bool,
    /// The step's budget and the lowered step's target, in milliseconds, `DRAG_BUDGET`
    /// and `DRAG_TARGET`; `None` where no drag is slow, as in a session test that sets no
    /// budget, every drag then exact at the fitted scale.
    pub budget: Option<[f64; 2]>,
    /// The GPU memory the fitted plan is made within, in bytes.
    pub memory: u64,
}

/// A gesture's choice ([`DragChoice::of`]) and what it was made from.
#[derive(Debug, Clone, PartialEq)]
pub struct DragChosen {
    pub lowering: Lowering,
    /// The step's exact cost, at the fitted scale, nothing frozen.
    pub exact: DragCost,
    /// Its cost with the operations of `freezing` frozen, where any would freeze.
    pub frozen: Option<DragCost>,
    /// The operations it would freeze, as indices into the step's plan's operations.
    pub freezing: Vec<usize>,
}

impl DragChoice {
    /// The choice for a step whose plan, as decision 16's hold takes it, is `held`, from
    /// `from`, the first of its operations the drag's tool binds, by the times `previous`
    /// kept from the last render, of the plan as it renders, `hosted`, its readouts hosted
    /// ([`Lowering::choose`]); `None` while a pass it reruns has no time, and past Fit
    /// where no operation may freeze, which decision 132 leaves exact. The operations it
    /// would freeze are those of `frozen`, the step's plan in the frozen layout at the
    /// fitted scale, planned only where one may (`freezing`).
    pub fn of(
        &self,
        previous: Option<&Pipeline>,
        held: &Plan,
        from: usize,
        hosted: impl FnOnce() -> Plan,
        frozen: impl FnOnce() -> Option<Plan>,
    ) -> Option<DragChosen> {
        let may_freeze = self.freezes && may_freeze(held, from);
        if self.zoomed && !may_freeze {
            return None;
        }
        let hosted = hosted();
        let previous = previous?;
        let exact = previous.drag_cost(&hosted, from, &[])?;
        let Some([budget, target]) = self.budget else {
            return Some(DragChosen {
                lowering: Lowering::Fitted,
                exact,
                frozen: None,
                freezing: Vec::new(),
            });
        };
        let freezing = (may_freeze.then(frozen).flatten())
            .map(|frozen| freezing(held, &frozen, from, self.memory, self.zoomed))
            .unwrap_or_default();
        // Zoomed, where nothing freezes, the gesture stays exact, decided once.
        if self.zoomed && freezing.is_empty() {
            return Some(DragChosen {
                lowering: Lowering::Fitted,
                exact,
                frozen: None,
                freezing,
            });
        }
        let frozen = (!freezing.is_empty())
            .then(|| previous.drag_cost(&hosted, from, &freezing))
            .flatten();
        let lowers = self.lowers && !self.zoomed;
        let scale = |cost| {
            lowers
                .then(|| drag_scale_within(cost, budget, target))
                .flatten()
        };
        let lowering = Lowering::choose(exact, frozen, budget, scale);
        let frozen_ms = frozen.map_or_else(
            || "nothing frozen".to_owned(),
            |frozen| format!("{:.2} ms frozen", frozen.total_ms()),
        );
        tracing::debug!(target: "pipe", "drag: {:.2} ms a step, {:.2} ms of it at full resolution, {frozen_ms}: {}", exact.total_ms(), exact.full_ms, lowering.name());
        Some(DragChosen {
            lowering,
            exact,
            frozen,
            freezing,
        })
    }
}

/// The operations a step of `plan` freezes, as indices into its operations: those after
/// `from`, the first the drag's tool binds, with a frozen key; none in a plan of the
/// ordinary layout. A step's cost leaves their frozen passes out, though the first frozen
/// step runs them ([`Pipeline::drag_cost`]).
pub fn frozen_after(plan: &Plan, from: usize) -> Vec<usize> {
    (plan.operations.iter().enumerate())
        .filter(|&(at, op)| at > from && op.frozen.is_some())
        .map(|(at, _)| at)
        .collect()
}

/// The operations of `plan` that freeze in it, its plan of the frozen layout's operations
/// with a frozen key, in its order: none in a plan of the ordinary layout.
pub fn frozen_operations(plan: &Plan) -> Vec<&'static str> {
    (plan.operations.iter())
        .filter(|op| op.frozen.is_some())
        .map(|op| op.id)
        .collect()
}

/// Refuses a pass of the operation `id` marked [`Pass::frozen_in_drag`] that is not one of
/// its whole-image passes, those up to and including its last
/// [`PassKind::Reduction`](apertrust_plugin::PassKind::Reduction) (decisions 15 and 176),
/// or that binds its output: a drag skipping the one would leave a per-pixel result of
/// the step's input stale, and the other's result would not survive the step in a working
/// buffer the operations after it reuse.
pub(super) fn refuse_misplaced(id: &'static str, passes: &[Pass]) -> Result<(), PlanError> {
    let whole_image = whole_image_passes(passes);
    let misplaced = (passes.iter().enumerate())
        .filter(|(_, pass)| pass.frozen_in_drag)
        .find(|&(index, pass)| {
            index >= whole_image
                || (pass.bindings.iter()).any(|binding| binding.resource == Resource::Output)
        });
    match misplaced {
        Some((_, pass)) => Err(PlanError::Frozen {
            operation: id,
            pass: pass.entry_point,
        }),
        None => Ok(()),
    }
}

#[cfg(test)]
mod tests {
    use apertrust_plugin::{Binding, Format, PassKind};

    use super::*;

    const OUTPUT: ImageDesc = ImageDesc::rgba(8, 6);

    /// A guided filter's shape: its coefficients from the input into scratch 0, frozen,
    /// then their apply into scratch 1 and `main` reading it, both rerun.
    fn passes() -> Vec<Pass> {
        let pass = |entry_point, kind, frozen_in_drag, bindings: &[(u32, Resource)]| Pass {
            entry_point,
            kind,
            bindings: (bindings.iter())
                .map(|&(binding, resource)| Binding::new(binding, resource))
                .collect(),
            size: Some([8, 6]),
            frozen_in_drag,
            ..Pass::per_pixel(vec![1, 2, 3, 4], vec![vec![5, 6]])
        };
        vec![
            pass(
                "coefficients",
                PassKind::Reduction,
                true,
                &[(0, Resource::Input), (10, Resource::Scratch(0))],
            ),
            pass(
                "apply",
                PassKind::Reduction,
                false,
                &[(10, Resource::Scratch(0)), (11, Resource::Scratch(1))],
            ),
            pass(
                "main",
                PassKind::PerPixel,
                false,
                &[
                    (0, Resource::Input),
                    (1, Resource::Output),
                    (11, Resource::Scratch(1)),
                ],
            ),
        ]
    }

    fn key(scale: f32, output: &ImageDesc, passes: &[Pass]) -> u64 {
        frozen(("guided", 1, 0), scale, output, passes).unwrap().key
    }

    #[test]
    fn an_operation_without_a_frozen_pass_has_no_frozen_key() {
        let mut passes = passes();
        passes[0].frozen_in_drag = false;
        assert_eq!(frozen(("guided", 1, 0), 0.5, &OUTPUT, &passes), None);
    }

    /// Results stay with the instance and the buffers that made them: another instance of
    /// the same operation with the same bytes, or the same passes bound to other scratch,
    /// has a key of its own.
    #[test]
    fn the_frozen_key_changes_with_the_bindings_and_the_instance() {
        let base = key(0.5, &OUTPUT, &passes());
        let mut rebound = passes();
        rebound[1].bindings[1] = Binding::new(11, Resource::Scratch(2));
        rebound[2].bindings[2] = Binding::new(11, Resource::Scratch(2));
        assert_ne!(key(0.5, &OUTPUT, &rebound), base, "the scratch bound");
        let mut renumbered = passes();
        renumbered[0].bindings[1] = Binding::new(12, Resource::Scratch(0));
        assert_ne!(key(0.5, &OUTPUT, &renumbered), base, "the binding's number");
        let second = frozen(("guided", 1, 1), 0.5, &OUTPUT, &passes());
        assert_ne!(second.unwrap().key, base, "the instance");
    }

    /// Of the output's description only its size and format count: an operation before
    /// it moves the rest at every step of a drag, temperature and colorin the white
    /// balance and the `maximum` they set from it, without changing a pixel it reads.
    #[test]
    fn the_frozen_key_ignores_the_rest_of_the_outputs_description() {
        let described = ImageDesc {
            maximum: [2.0, 1.0, 1.5],
            white_balance: [2.1, 1.0, 1.4],
            sensor_origin: [2, 4],
            origin: [16, 32],
            ..OUTPUT
        };
        assert_eq!(
            key(0.5, &described, &passes()),
            key(0.5, &OUTPUT, &passes())
        );
    }

    /// Any pass's own bytes, frozen or rerun, move it, so a drag of the operation's own
    /// tool never freezes it: its uniforms, tables, size, kind and entry point, its scale,
    /// its output image, and which passes it runs.
    #[test]
    fn the_frozen_key_changes_with_the_operations_own_bytes() {
        let base = key(0.5, &OUTPUT, &passes());
        type Change = fn(&mut Vec<Pass>);
        let changed: [(&str, Change); 7] = [
            ("a frozen pass's uniforms", |p| p[0].params[0] = 9),
            ("a rerun pass's uniforms", |p| p[2].params[3] = 9),
            ("a pass's tables", |p| p[1].tables[0].push(7)),
            ("a pass's size", |p| p[0].size = Some([4, 3])),
            ("a pass's kind", |p| {
                p[1].kind = PassKind::Spatial { radius: 1 };
            }),
            ("a pass's entry point", |p| p[1].entry_point = "apply_2"),
            ("a pass fewer", |p| {
                p.remove(1);
            }),
        ];
        for (what, change) in changed {
            let mut passes = passes();
            change(&mut passes);
            assert_ne!(key(0.5, &OUTPUT, &passes), base, "{what}");
        }
        assert_ne!(key(0.25, &OUTPUT, &passes()), base, "the scale");
        let smaller = ImageDesc::rgba(8, 5);
        assert_ne!(key(0.5, &smaller, &passes()), base, "the output's size");
        let mosaic = ImageDesc {
            format: Format::Mosaic,
            ..OUTPUT
        };
        assert_ne!(key(0.5, &mosaic, &passes()), base, "the output's format");
        assert_ne!(
            frozen(("other", 1, 0), 0.5, &OUTPUT, &passes())
                .unwrap()
                .key,
            base,
            "the operation"
        );
        assert_ne!(
            frozen(("guided", 2, 0), 0.5, &OUTPUT, &passes())
                .unwrap()
                .key,
            base,
            "the version"
        );
    }

    #[test]
    fn a_frozen_whole_image_pass_is_taken() {
        let mut passes = passes();
        assert_eq!(refuse_misplaced("guided", &passes).ok(), Some(()));
        // A pass between whole-image ones is one of them, as decision 15 counts it.
        passes[1].kind = PassKind::PerPixel;
        passes[2].kind = PassKind::Reduction;
        passes[1].frozen_in_drag = true;
        assert_eq!(refuse_misplaced("guided", &passes).ok(), Some(()));
    }

    #[test]
    fn a_frozen_pass_after_the_last_whole_image_pass_is_refused() {
        let mut passes = passes();
        passes[2].frozen_in_drag = true;
        assert!(matches!(
            refuse_misplaced("guided", &passes),
            Err(PlanError::Frozen {
                operation: "guided",
                pass: "main",
            })
        ));
        // An operation with no whole-image pass has none to freeze.
        let mut per_pixel = vec![Pass::per_pixel(Vec::new(), Vec::new())];
        per_pixel[0].frozen_in_drag = true;
        assert!(matches!(
            refuse_misplaced("exposure", &per_pixel),
            Err(PlanError::Frozen {
                operation: "exposure",
                pass: "main",
            })
        ));
    }

    /// A frozen result in the output would be left in a working buffer the operations
    /// after it write, so it would not survive the step.
    #[test]
    fn a_frozen_pass_that_binds_the_output_is_refused() {
        let mut passes = passes();
        passes[0].bindings.push(Binding::new(1, Resource::Output));
        assert!(matches!(
            refuse_misplaced("guided", &passes),
            Err(PlanError::Frozen {
                operation: "guided",
                pass: "coefficients",
            })
        ));
        // Unmarked, it is a whole-image pass as any other.
        passes[0].frozen_in_drag = false;
        assert_eq!(refuse_misplaced("guided", &passes).ok(), Some(()));
    }
}
