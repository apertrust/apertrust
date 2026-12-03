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

//! A viewport pipeline trimmed to what it keeps as the session frees memory
//! (`Command::FreeMemory`, decision 122; `docs/engine.md`, Freeing memory): its compiled
//! kernels and the raw stage's output, its first cache point, every other buffer freed; and
//! built again from them, as a rebuild keeps a cache point (decision 28).

use super::*;

/// What a pipeline keeps once trimmed ([`Pipeline::trim`]): its kernels, and the raw
/// stage's output, its first cache point, with the key it holds; the next plan's
/// pipeline is built from it ([`Pipeline::from_trimmed`]).
pub(crate) struct Trimmed {
    /// The plan the pipeline ran, whose cache points the next plan's are found in by key.
    plan: Plan,
    /// Per working buffer of that plan, the one kept: the raw stage's output's alone.
    work: Vec<Option<GpuImage>>,
    /// Per cache point of that plan, the key its buffer holds: the first's alone.
    held: Vec<Option<u64>>,
    kernels: Kernels,
}

impl Trimmed {
    /// The bytes of GPU memory it keeps: the raw stage's output.
    pub(crate) fn bytes(&self) -> u64 {
        (self.work.iter().flatten())
            .map(|image| image.buffer().size())
            .sum()
    }

    /// The kernels the pipeline compiled, and those it took after ([`Self::take_kernels`]).
    pub(crate) fn kernels(&self) -> &Kernels {
        &self.kernels
    }

    /// Takes every kernel of `other` it lacks, a detail's, so the pipelines built again
    /// compile none of them.
    pub(crate) fn take_kernels(&mut self, other: &Kernels) {
        self.kernels.merge(other);
    }
}

impl Pipeline {
    /// Trims the pipeline to its kernels and the raw stage's output, its first cache
    /// point (in a viewport the full-resolution image the raw stage ends with, demosaic's,
    /// or a tiled viewport's photosites before its tiles), with the key it holds: every
    /// other working and scratch buffer, its other cache points, its edit cache and its
    /// whole-image results are freed with its passes. A plan with no cache point, or one
    /// not yet written, keeps the kernels alone.
    pub(crate) fn trim(self) -> Trimmed {
        let Self {
            plan,
            work,
            held,
            kernels,
            ..
        } = self;
        let raw = (plan.cached.first())
            .filter(|_| held.first().copied().flatten().is_some())
            .map(|&op| plan.operations[op].output);
        let work = (work.into_iter().enumerate())
            .map(|(index, image)| (raw == Some(Buffer::Work(index))).then_some(image))
            .collect();
        let held = (held.into_iter().enumerate())
            .map(|(point, key)| key.filter(|_| point == 0 && raw.is_some()))
            .collect();
        Trimmed {
            plan,
            work,
            held,
            kernels,
        }
    }

    /// The pipeline of `plan` over `input`, built from what `trimmed` kept: its kernels,
    /// and the raw stage's output where `plan`'s first cache point has its key and size, so
    /// its first render starts after it; every other buffer made anew.
    pub(crate) async fn from_trimmed(
        gpu: &GpuContext,
        plan: Plan,
        input: GpuImage,
        trimmed: Trimmed,
    ) -> Result<Self, ComputeError> {
        let Trimmed {
            plan: old,
            mut work,
            held,
            kernels,
        } = trimmed;
        let mut kept = Kept::nothing(input, &plan);
        kept.kernels = kernels;
        (kept.work, kept.held) = cache_points(&old, &held, &mut work, &plan);
        let points = kept.held.iter().flatten().count();
        tracing::debug!(
            target: "pipe",
            "built again after memory was freed: kept {}, the raw stage's output {}",
            count(kept.kernels.compiled.len(), "kernel", "kernels"),
            if points == 0 { "not kept" } else { "kept" }
        );
        // The buffer no cache point took, freed before the pipeline makes its own.
        drop(work);
        Self::build(gpu, plan, kept).await
    }
}
