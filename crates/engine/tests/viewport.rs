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

//! The viewport pipe on a GPU adapter, hardware or software: a render that restarts
//! from a cache point gives the same image, bit for bit, as a full render of the same
//! edit (`docs/engine.md`, Testing), and it restarts where the change allows. On the
//! same adapter opened to bind less than demosaic's image at once, the viewport
//! demosaics and downscales tile by tile, and gives the untiled viewport's image bit
//! for bit (decision 14). A pipeline rebuilt because an operation joined or left or the
//! viewport grew keeps its kernels and the cache points that still hold, runs the raw
//! stage before its first cache point only when a change reaches it, and gives a fresh
//! pipeline's image bit for bit (decision 28). An operation's whole-image passes run
//! only when their own key changes, not when only its later passes' parameters do, and
//! their result is kept across a rebuild (decision 15); haze removal's estimate at full
//! resolution across a new viewport size too (decision 15). A render in chunks, each a
//! submission of its own, gives the one submission's image bit for bit, untiled and in
//! tiles, and so does one whose passes past the bound are cut into row strips (decision
//! 112).

mod common;

use common::{CAMERA_REFERENCE, X_TRANS};

use apertrust_engine::compute::{GpuImage, Timings};
use apertrust_engine::gpu::{GpuContext, GpuOptions};
use apertrust_engine::pipeline::{
    self, CHUNK_BOUND, Chunking, Instance, Limits, Pipe, Pipeline, Plan, PlannedOperation,
};
use apertrust_plugin::{Format, ImageContext, ImageDesc, Pattern, Resource};

const VIEWPORT: Pipe = Pipe::Viewport {
    width: 40,
    height: 40,
};

/// A raw `sensor` photosites across and down, its active area `crop` and its declared
/// image `declared`: a colour gradient with a corner that clips.
struct Scene {
    cfa: Pattern<u32>,
    sensor: (u32, u32),
    crop: [u32; 4],
    declared: [u32; 4],
}

impl Scene {
    /// A small Bayer raw, its declared crop inside its active area.
    fn small() -> Self {
        Self {
            cfa: Pattern {
                width: 2,
                height: 2,
                values: vec![0, 1, 1, 2],
            },
            sensor: (96, 72),
            crop: [2, 2, 92, 68],
            declared: [6, 4, 84, 62],
        }
    }

    /// A raw whose demosaiced image, about 6 MB, is far larger than `SMALL_BINDING`.
    fn large(cfa: Pattern<u32>) -> Self {
        Self {
            cfa,
            sensor: (767, 514),
            crop: [2, 3, 762, 508],
            declared: [5, 6, 752, 500],
        }
    }

    /// A raw whose sides, active area and declared image are all odd.
    fn odd(cfa: Pattern<u32>) -> Self {
        Self {
            cfa,
            sensor: (135, 101),
            crop: [2, 3, 131, 97],
            declared: [5, 6, 125, 91],
        }
    }

    fn raw(&self) -> Vec<u16> {
        let (width, height) = self.sensor;
        let cfa = &self.cfa;
        (0..width * height)
            .map(|i| {
                let (x, y) = (i % width, i / width);
                let c = cfa.values[((y % cfa.height) * cfa.width + x % cfa.width) as usize] as f32;
                let level =
                    0.1 + 0.6 * x as f32 / width as f32 + 0.1 * c + 0.2 * y as f32 / height as f32;
                (level.min(1.0) * 4000.0).round() as u16
            })
            .collect()
    }

    fn image(&self) -> ImageContext {
        common::image(self.sensor, &self.cfa, self.crop, self.declared)
    }

    fn plan(&self, gpu: &GpuContext, settings: &[(&str, &str, f32)], pipe: Pipe) -> pipeline::Plan {
        self.plan_within(settings, pipe, &Limits::of(gpu))
    }

    /// [`Self::plan`] within `limits`, as for a GPU that binds less.
    fn plan_within(
        &self,
        settings: &[(&str, &str, f32)],
        pipe: Pipe,
        limits: &Limits,
    ) -> pipeline::Plan {
        let sensor = ImageDesc::new(self.sensor.0, self.sensor.1, Format::Mosaic16);
        pipeline::plan(
            &self.instances(settings),
            &self.image(),
            sensor,
            pipe,
            limits,
        )
        .unwrap()
    }

    /// The default pipeline with these parameters set, as an edit sets them, and every
    /// operation an unedited photo does not run that a setting names, with its settings,
    /// as a tool's binding adds it (decision 28); no tools, so the tests stay about
    /// the pipeline.
    fn instances(&self, settings: &[(&str, &str, f32)]) -> Vec<Instance<'static>> {
        common::instances(&self.image(), settings)
    }

    fn upload(&self, gpu: &GpuContext) -> GpuImage {
        GpuImage::upload_mosaic(gpu, self.sensor.0, self.sensor.1, &self.raw()).unwrap()
    }

    /// A fresh pipeline's full render of these settings.
    fn fresh(&self, gpu: &GpuContext, settings: &[(&str, &str, f32)], pipe: Pipe) -> Vec<[f32; 4]> {
        let plan = self.plan(gpu, settings, pipe);
        let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, self.upload(gpu))).unwrap();
        pipeline.render(gpu).unwrap();
        pipeline.output().download(gpu).unwrap()
    }

    /// Updates the pipeline to these settings, renders, and checks where the render
    /// began, that it ran every pass from there to the end and the raw stage only if it
    /// began there, and that it matches a full render bit for bit.
    fn change(
        &self,
        gpu: &GpuContext,
        pipeline: Pipeline,
        settings: &[(&str, &str, f32)],
        pipe: Pipe,
        starts_at: &str,
    ) -> Pipeline {
        self.change_kept(gpu, pipeline, settings, pipe, starts_at, Kept::NOTHING)
    }

    /// [`Self::change`], the render running none of the whole-image passes of the
    /// operations `kept` names, whose results their scratch holds (decision 15).
    fn change_keeping(
        &self,
        gpu: &GpuContext,
        pipeline: Pipeline,
        settings: &[(&str, &str, f32)],
        pipe: Pipe,
        starts_at: &str,
        kept: &[&str],
    ) -> Pipeline {
        let kept = Kept {
            whole: kept,
            ..Kept::NOTHING
        };
        self.change_kept(gpu, pipeline, settings, pipe, starts_at, kept)
    }

    /// [`Self::change`], the render running none of the passes of the full-resolution
    /// part of the operations `estimated` names, whose results their scratch holds
    /// (decision 15).
    fn change_keeping_estimate(
        &self,
        gpu: &GpuContext,
        pipeline: Pipeline,
        settings: &[(&str, &str, f32)],
        pipe: Pipe,
        starts_at: &str,
        estimated: &[&str],
    ) -> Pipeline {
        let kept = Kept {
            estimate: estimated,
            ..Kept::NOTHING
        };
        self.change_kept(gpu, pipeline, settings, pipe, starts_at, kept)
    }

    fn change_kept(
        &self,
        gpu: &GpuContext,
        pipeline: Pipeline,
        settings: &[(&str, &str, f32)],
        pipe: Pipe,
        starts_at: &str,
        kept: Kept,
    ) -> Pipeline {
        let plan = self.plan(gpu, settings, pipe);
        let mut pipeline = pollster::block_on(pipeline.update(gpu, plan)).unwrap();
        let timings = pipeline.render(gpu).unwrap();
        assert_eq!(timings.passes[0].0, starts_at, "{settings:?}");
        restarts_where_it_says(pipeline.plan(), &timings, starts_at, kept);
        let restarted = pipeline.output().download(gpu).unwrap();
        let full = self.fresh(gpu, settings, pipe);
        assert_eq!(restarted.len(), full.len());
        if let Some(i) = restarted
            .iter()
            .zip(&full)
            .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
        {
            panic!(
                "{settings:?}: pixel {i} is {:?} after a restart, {:?} in a full render",
                restarted[i], full[i]
            );
        }
        pipeline
    }
}

/// The whole-image passes a render keeps rather than runs: every one of the operations
/// `whole` names (decision 15), and those of the full-resolution part of the operations
/// `estimate` names (decision 15).
#[derive(Clone, Copy)]
struct Kept<'a> {
    whole: &'a [&'a str],
    estimate: &'a [&'a str],
}

impl Kept<'_> {
    const NOTHING: Self = Self {
        whole: &[],
        estimate: &[],
    };

    /// How many of `op`'s passes, from its first, the render keeps.
    fn passes(&self, op: &PlannedOperation) -> usize {
        let Some(whole) = op.whole_image else {
            return 0;
        };
        if self.whole.contains(&op.id) {
            whole.passes
        } else if self.estimate.contains(&op.id) {
            whole.full_resolution.map_or(0, |part| part.passes)
        } else {
            0
        }
    }
}

/// The labels a render gives these operations' passes in its timings, in dispatch order,
/// without the passes `kept` names.
fn labels(operations: &[PlannedOperation], kept: Kept) -> Vec<&'static str> {
    operations
        .iter()
        .flat_map(|op| {
            let skipped = kept.passes(op);
            op.passes[skipped..].iter().map(|pass| {
                if pass.entry_point == "main" {
                    op.id
                } else {
                    pass.entry_point
                }
            })
        })
        .collect()
}

/// The render ran the plan's passes from one to the last, the first `starts_at`, but the
/// passes `kept` names, and none of the raw stage's up to its first cache point,
/// demosaic's image or, in tiles, the raw stage's output, unless it began there.
fn restarts_where_it_says(plan: &Plan, timings: &Timings, starts_at: &str, kept: Kept) {
    for id in kept.whole.iter().chain(kept.estimate) {
        let op = plan.operations.iter().find(|op| op.id == *id);
        assert!(
            op.is_some_and(|op| kept.passes(op) > 0),
            "{id} has no whole-image passes to keep"
        );
    }
    let all = labels(&plan.operations, kept);
    let ran: Vec<&str> = timings.passes.iter().map(|(name, _)| *name).collect();
    assert_eq!(ran, all[all.len() - ran.len()..], "the passes to the end");
    let end = plan.cached.first().map_or(0, |&op| op + 1);
    let raw_stage = labels(&plan.operations[..end], Kept::NOTHING);
    if !raw_stage.contains(&starts_at) {
        assert!(
            ran.iter().all(|name| !raw_stage.contains(name)),
            "the raw stage ran: {ran:?}"
        );
    }
}

fn default_gpu() -> GpuContext {
    pollster::block_on(GpuContext::new(&GpuOptions::default()))
        .expect("a GPU adapter, hardware or software")
}

#[test]
fn a_restarted_render_equals_a_full_one_and_starts_where_the_change_does() {
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    assert!(plan.tiled.is_none());
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    let first = pipeline.render(&gpu).unwrap();
    assert_eq!(first.passes[0].0, "rawprepare");
    let ids: Vec<_> = pipeline.plan().operations.iter().map(|op| op.id).collect();
    assert!(ids.contains(&"downscale"), "{ids:?}");
    let desc = pipeline.output().desc();
    assert_eq!((desc.width, desc.height), (40, 30));

    // Exposure reads the downscale, a cache point.
    let exposure = ("exposure", "exposure", 0.5);
    pipeline = scene.change(&gpu, pipeline, &[exposure], VIEWPORT, "exposure");
    // The first change to AgX also starts at the downscale and keeps AgX's input;
    // the next starts at AgX.
    let saturation = |value| ("agx", "look_saturation", value);
    pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.2)],
        VIEWPORT,
        "exposure",
    );
    pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.4)],
        VIEWPORT,
        "agx",
    );
    // A change upstream of the kept input leaves only the downscale valid.
    let exposure = ("exposure", "exposure", 0.7);
    pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.4)],
        VIEWPORT,
        "exposure",
    );
    // A raw-stage change runs everything.
    // Camera reference: As shot applies the photo's own coefficients whatever the
    // stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", CAMERA_REFERENCE);
    pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.4), red],
        VIEWPORT,
        "rawprepare",
    );
    // A smaller viewport fits the pipeline's buffers, and demosaic's image is still
    // valid: the render starts at the downscale.
    let smaller = Pipe::Viewport {
        width: 24,
        height: 24,
    };
    let pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.4), red],
        smaller,
        "downscale",
    );
    // A larger one needs larger buffers: the pipeline is rebuilt, keeping demosaic's
    // image, and starts at the downscale (decision 28).
    let larger = Pipe::Viewport {
        width: 60,
        height: 60,
    };
    scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.4), red],
        larger,
        "downscale",
    );
}

#[test]
fn an_operation_joining_or_leaving_keeps_the_kernels_and_cache_points_that_hold() {
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let untouched = pipeline.output().download(&gpu).unwrap();
    let kernels = pipeline.kernels();

    // Grain joins after the downscale: the pipeline is rebuilt, keeping demosaic's image
    // and its downscale, and compiles only grain's kernel.
    let grain = |strength| ("grain", "strength", strength);
    pipeline = scene.change(&gpu, pipeline, &[grain(25.0)], VIEWPORT, "exposure");
    assert_eq!(pipeline.kernels(), kernels + 1);
    assert!(pipeline.output().download(&gpu).unwrap() != untouched);
    // Two grain changes: the first keeps grain's input, the second starts there.
    pipeline = scene.change(&gpu, pipeline, &[grain(40.0)], VIEWPORT, "exposure");
    pipeline = scene.change(&gpu, pipeline, &[grain(50.0)], VIEWPORT, "grain");

    // Grain leaves: the edit cache still holds AgX's output, now colorout's input, and
    // the frame is the untouched one again.
    pipeline = scene.change(&gpu, pipeline, &[], VIEWPORT, "colorout");
    let left = pipeline.output().download(&gpu).unwrap();
    assert!(
        left.iter()
            .zip(&untouched)
            .all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits))
    );
    assert_eq!(pipeline.kernels(), kernels + 1);

    // Vignette joins, then grain again before it, each starting at its own input, which
    // the edit cache holds; grain's kernel is not compiled again.
    let vignette = ("vignette", "brightness", -0.5);
    pipeline = scene.change(&gpu, pipeline, &[vignette], VIEWPORT, "vignette");
    assert_eq!(pipeline.kernels(), kernels + 2);
    pipeline = scene.change(&gpu, pipeline, &[grain(50.0), vignette], VIEWPORT, "grain");
    assert_eq!(pipeline.kernels(), kernels + 2);

    // A larger viewport keeps demosaic's image and starts at the downscale.
    let larger = Pipe::Viewport {
        width: 60,
        height: 60,
    };
    let pipeline = scene.change(
        &gpu,
        pipeline,
        &[grain(50.0), vignette],
        larger,
        "downscale",
    );
    assert_eq!(pipeline.kernels(), kernels + 2);
}

#[test]
fn a_tiled_viewport_rebuilt_keeps_the_raw_stages_output() {
    let gpu = small_gpu();
    let scene = Scene::large(Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    });
    let plan = scene.plan(&gpu, &[], SMALL_VIEWPORT);
    assert!(plan.tiled.is_some());
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let kernels = pipeline.kernels();

    // Grain joins after the tiles: the viewport image is kept, a cache point.
    let grain = [("grain", "strength", 25.0)];
    pipeline = scene.change(&gpu, pipeline, &grain, SMALL_VIEWPORT, "exposure");
    assert_eq!(pipeline.kernels(), kernels + 1);
    // A larger viewport, whose image still binds within the limit, keeps the raw
    // stage's output and starts at the tiles.
    let larger = Pipe::Viewport {
        width: 220,
        height: 220,
    };
    pipeline = scene.change(&gpu, pipeline, &grain, larger, "region");
    assert!(pipeline.plan().tiled.is_some());
    // Grain leaves.
    pipeline = scene.change(&gpu, pipeline, &[], larger, "exposure");
    assert_eq!(pipeline.kernels(), kernels + 1);
    // Grain joins with a raw-stage change, which no cache point holds.
    // Camera reference: As shot applies the photo's own coefficients whatever the
    // stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", CAMERA_REFERENCE);
    scene.change(&gpu, pipeline, &[grain[0], red], larger, "rawprepare");
}

#[test]
fn a_rebuild_with_a_change_before_a_cache_point_runs_from_there() {
    // The session renders the commands that arrived together at once, so a raw-stage
    // change can come with an operation joining, as when a demosaic setting changes in
    // the same batch as Grain's first step: the cache points' keys change, and the
    // rebuild keeps none of them.
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let grain = ("grain", "strength", 25.0);
    // Camera reference: As shot applies the photo's own coefficients whatever the
    // stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", CAMERA_REFERENCE);
    pipeline = scene.change(&gpu, pipeline, &[grain, red], VIEWPORT, "rawprepare");
    // Grain leaves while exposure changes: demosaic's image and its downscale hold.
    let exposure = ("exposure", "exposure", 0.5);
    pipeline = scene.change(&gpu, pipeline, &[red, exposure], VIEWPORT, "exposure");
    // Grain joins while temperature goes back.
    let larger = Pipe::Viewport {
        width: 60,
        height: 60,
    };
    scene.change(&gpu, pipeline, &[grain, exposure], larger, "rawprepare");
}

#[test]
fn a_band_drag_runs_the_tone_equalizers_main_alone() {
    // The mask's whole-image passes are keyed apart from `main`, so while only the bands
    // change their result stays in scratch, across a rebuild too, and no frame after the
    // first runs them; a mask setting or a change upstream runs them again (decision 15).
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let band = |ev| ("toneequal", "shadows", ev);
    let kept = &["toneequal"];
    // It joins with EIGF, its default filter, and runs every pass.
    pipeline = scene.change(&gpu, pipeline, &[band(0.5)], VIEWPORT, "exposure");
    let whole = pipeline
        .plan()
        .operations
        .iter()
        .find(|op| op.id == "toneequal");
    assert!(
        whole
            .and_then(|op| op.whole_image)
            .is_some_and(|w| w.passes == 5)
    );
    // A drag: its first step keeps the tone equalizer's input, the next starts there.
    for (ev, starts_at) in [(0.8, "exposure"), (1.0, "toneequal"), (-0.4, "toneequal")] {
        pipeline = scene.change_keeping(&gpu, pipeline, &[band(ev)], VIEWPORT, starts_at, kept);
    }
    // A mask setting runs them from its input, which the edit cache holds; then the
    // bands alone again do not.
    let boost = ("toneequal", "exposure_boost", 1.0);
    let settings = [band(-0.4), boost];
    pipeline = scene.change(&gpu, pipeline, &settings, VIEWPORT, "eigf_downsample");
    let settings = [band(0.6), boost];
    pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "toneequal", kept);
    // A change upstream runs them.
    let exposure = ("exposure", "exposure", 0.5);
    let settings = [exposure, band(0.6), boost];
    pipeline = scene.change(&gpu, pipeline, &settings, VIEWPORT, "exposure");
    // Grain joins after it: the rebuild keeps their result with its key, and the render
    // from the downscale's cache point does not run them, nor the drag after it.
    let grain = ("grain", "strength", 25.0);
    let settings = [exposure, band(0.6), boost, grain];
    pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "exposure", kept);
    let settings = [exposure, band(0.9), boost, grain];
    pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "exposure", kept);
    // A larger viewport changes their scale and size: they run again.
    let larger = Pipe::Viewport {
        width: 60,
        height: 60,
    };
    scene.change(&gpu, pipeline, &settings, larger, "downscale");
}

#[test]
fn a_haze_removal_strength_drag_runs_its_main_alone() {
    // Strength and distance act only in `main` (decision 15); the sign of the strength
    // orders the transmission's filters, so crossing zero runs them again.
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let strength = |s| ("hazeremoval", "strength", s);
    let kept = &["hazeremoval"];
    // Its input is the downscale, a cache point: every render starts there.
    pipeline = scene.change(&gpu, pipeline, &[strength(0.3)], VIEWPORT, "image_rows");
    for value in [0.5, 0.9] {
        let settings = [strength(value)];
        pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "hazeremoval", kept);
    }
    let distance = ("hazeremoval", "distance", 0.6);
    let settings = [strength(0.9), distance];
    pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "hazeremoval", kept);
    // Grain joins: the rebuild keeps their result with its key, and the drag after it
    // still runs `main` alone.
    let grain = ("grain", "strength", 25.0);
    for value in [0.9, 0.7] {
        let settings = [strength(value), distance, grain];
        pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "hazeremoval", kept);
    }
    let settings = [strength(-0.3), distance, grain];
    scene.change(&gpu, pipeline, &settings, VIEWPORT, "image_rows");
}

#[test]
fn a_tones_drag_runs_its_main_alone() {
    // Only `main`'s uniforms hold the four shifts (decision 131), so while only they
    // change the guide and the anchors stay in scratch and no frame after the first runs
    // their passes; a change upstream runs them again (decision 15).
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let shadows = |ev| ("tones", "shadows", ev);
    let kept = &["tones"];
    // It joins after exposure, the edit cache's point, and runs every pass.
    pipeline = scene.change(&gpu, pipeline, &[shadows(1.0)], VIEWPORT, "exposure");
    // A drag: its first step keeps Tones' input, the next starts there.
    for (ev, starts_at) in [(1.5, "exposure"), (-0.5, "tones"), (3.0, "tones")] {
        pipeline = scene.change_keeping(&gpu, pipeline, &[shadows(ev)], VIEWPORT, starts_at, kept);
    }
    let settings = [shadows(3.0), ("tones", "highlights", -2.0)];
    pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "tones", kept);
    // A change upstream runs them.
    let exposure = ("exposure", "exposure", 0.5);
    let settings = [exposure, shadows(3.0), ("tones", "highlights", -2.0)];
    scene.change(&gpu, pipeline, &settings, VIEWPORT, "exposure");
}

#[test]
fn haze_removal_estimates_from_the_viewports_full_resolution() {
    // Decision 15: in the untiled viewport, haze removal's whole-image passes bind the
    // full-resolution image the downscale read, with no copy of it, and run at its size,
    // their scratch 24 bytes a pixel of it, and `plane_downscale` brings the
    // transmission's input to the viewport's size for `main`, 4 bytes a pixel of it more.
    // A change upstream reruns that estimate, every frame a fresh pipeline's; in a tiled
    // viewport, whose full resolution exists a tile at a time, it estimates at the
    // viewport's scale.
    let gpu = default_gpu();
    let scene = Scene::small();
    let strength = [("hazeremoval", "strength", 0.9)];
    let plan = scene.plan(&gpu, &strength, VIEWPORT);
    let haze = plan
        .operations
        .iter()
        .find(|op| op.id == "hazeremoval")
        .unwrap();
    assert!(haze.full_resolution.is_some());
    let binds = |op: &PlannedOperation, resource: Resource| {
        op.passes[0].bindings.iter().any(|b| b.resource == resource)
    };
    assert!(binds(haze, Resource::FullResolution));
    let entry_points: Vec<&str> = haze.passes.iter().map(|p| p.entry_point).collect();
    assert_eq!(
        entry_points[entry_points.len() - 2..],
        ["plane_downscale", "main"]
    );
    let [.., width, height] = scene.declared;
    let full = u64::from(width * height);
    let viewport = u64::from(haze.output_desc.width * haze.output_desc.height);
    assert!(viewport < full);
    let partials = width.div_ceil(4).div_ceil(16) * height.div_ceil(4).div_ceil(16);
    let fixed = 2048 * 4 + 16 * 4 + u64::from(partials) * 16;
    let bytes: u64 = haze.scratch.iter().map(|&i| plan.scratch[i]).sum();
    assert_eq!(bytes, 24 * full + fixed + 4 * viewport);

    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    // A raw-stage change reruns everything, the estimate at full resolution among it.
    // Camera reference: As shot applies the photo's own coefficients whatever the
    // stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", CAMERA_REFERENCE);
    scene.change(&gpu, pipeline, &[strength[0], red], VIEWPORT, "rawprepare");

    let limits = Limits {
        budget: 16 << 10,
        ..Limits::of(&gpu)
    };
    let tiled = scene.plan_within(&strength, VIEWPORT, &limits);
    assert!(tiled.tiled.is_some());
    let haze = tiled
        .operations
        .iter()
        .find(|op| op.id == "hazeremoval")
        .unwrap();
    assert!(haze.full_resolution.is_none());
    assert!(binds(haze, Resource::Input));
}

#[test]
fn a_resize_keeps_haze_removals_estimate() {
    // Decision 15, amended: haze removal's passes up to its guided filter's result run
    // over the full-resolution image and are keyed on it, nothing of the viewport's size
    // in their key, so a larger viewport, a rebuild, and a smaller one, in place, run
    // only `plane_downscale` and `main` of its passes; a strength drag runs `main` alone,
    // and a raw-stage change both parts. Every frame is a fresh pipeline's at its size.
    let gpu = default_gpu();
    let scene = Scene::small();
    let strength = |s| ("hazeremoval", "strength", s);
    let haze = |plan: &Plan| {
        let op = plan.operations.iter().find(|op| op.id == "hazeremoval");
        op.unwrap().clone()
    };
    let plan = scene.plan(&gpu, &[strength(0.9)], VIEWPORT);
    let planned = haze(&plan);
    let whole = planned.whole_image.unwrap();
    let part = whole.full_resolution.unwrap();
    assert_eq!(planned.passes[part.passes - 1].entry_point, "guide_result");
    let after: Vec<&str> = planned.passes[part.passes..whole.passes]
        .iter()
        .map(|pass| pass.entry_point)
        .collect();
    assert_eq!(after, ["plane_downscale"]);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();

    let estimated = &["hazeremoval"];
    let larger = Pipe::Viewport {
        width: 60,
        height: 60,
    };
    let smaller = Pipe::Viewport {
        width: 24,
        height: 24,
    };
    // The larger rebuilds the pipeline, the smaller fits its buffers.
    for (pipe, in_place) in [(larger, false), (smaller, true)] {
        let settings = [strength(0.9)];
        let resized = scene.plan(&gpu, &settings, pipe);
        assert_eq!(pipeline.accepts(&resized), in_place);
        pipeline =
            scene.change_keeping_estimate(&gpu, pipeline, &settings, pipe, "downscale", estimated);
        let resized = haze(pipeline.plan());
        assert!(resized.full_resolution.is_some());
        assert_eq!(
            resized.whole_image.and_then(|w| w.full_resolution),
            Some(part)
        );
    }
    // A strength drag: its input, the downscale, is a cache point.
    let kept = &["hazeremoval"];
    for value in [0.7, 0.5] {
        let settings = [strength(value)];
        pipeline = scene.change_keeping(&gpu, pipeline, &settings, smaller, "hazeremoval", kept);
    }
    // A raw-stage change runs both parts.
    // Camera reference: As shot applies the photo's own coefficients whatever the
    // stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", CAMERA_REFERENCE);
    scene.change(&gpu, pipeline, &[strength(0.5), red], smaller, "rawprepare");
}

#[test]
fn a_rebuild_after_a_smaller_viewport_keeps_haze_removals_estimate() {
    // A smaller viewport taken in place leaves haze removal's viewport plane the size the
    // larger one made, so a rebuild at the smaller size, as grain joining makes, cannot
    // move its whole result, whose key still holds: it moves the full-resolution part's,
    // and runs `plane_downscale` and `main` of its passes (decision 15).
    let gpu = default_gpu();
    let scene = Scene::small();
    let strength = |s| ("hazeremoval", "strength", s);
    let larger = Pipe::Viewport {
        width: 60,
        height: 60,
    };
    let smaller = Pipe::Viewport {
        width: 24,
        height: 24,
    };
    let plan = scene.plan(&gpu, &[strength(0.9)], larger);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let estimated = &["hazeremoval"];
    let settings = [strength(0.9)];
    assert!(pipeline.accepts(&scene.plan(&gpu, &settings, smaller)));
    pipeline =
        scene.change_keeping_estimate(&gpu, pipeline, &settings, smaller, "downscale", estimated);
    let grain = ("grain", "strength", 25.0);
    let settings = [strength(0.9), grain];
    assert!(!pipeline.accepts(&scene.plan(&gpu, &settings, smaller)));
    pipeline =
        scene.change_keeping_estimate(&gpu, pipeline, &settings, smaller, "downscale", estimated);
    // A strength drag after it runs `main` alone again.
    let settings = [strength(0.7), grain];
    let kept = &["hazeremoval"];
    scene.change_keeping(&gpu, pipeline, &settings, smaller, "hazeremoval", kept);
}

#[test]
fn a_local_contrast_detail_drag_runs_its_pyramid_again() {
    // The local laplacian filter's every parameter feeds its pyramid: nothing is kept.
    // The bilateral grid's detail acts only in `main`, so a drag of it keeps the grid.
    let gpu = default_gpu();
    let scene = Scene::small();
    let plan = scene.plan(&gpu, &[], VIEWPORT);
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();
    let detail = |d| ("bilat", "detail", d);
    pipeline = scene.change(&gpu, pipeline, &[detail(0.5)], VIEWPORT, "exposure");
    pipeline = scene.change(&gpu, pipeline, &[detail(0.6)], VIEWPORT, "exposure");
    pipeline = scene.change(&gpu, pipeline, &[detail(0.7)], VIEWPORT, "ll_reduce_input");
    // The bilateral grid, choice 0: other passes, so a rebuild, which keeps the edit
    // cache at local contrast's input.
    let grid = ("bilat", "mode", 0.0);
    pipeline = scene.change(&gpu, pipeline, &[grid, detail(0.7)], VIEWPORT, "bl_splat");
    for value in [0.9, 1.0] {
        let settings = [grid, detail(value)];
        pipeline = scene.change_keeping(&gpu, pipeline, &settings, VIEWPORT, "bilat", &["bilat"]);
    }
}

#[test]
fn a_raw_stage_restart_keeps_highlight_reconstructions_statistic() {
    // Planned as for a GPU that binds less, the raw stage runs in row strips and the
    // viewport demosaics in tiles, so no cache point of the untiled plan holds and the
    // render starts at rawprepare. Highlight reconstruction's statistic is the same in
    // strips, and its key holds across the rebuild: only its inpainting runs (decisions
    // 14 and 15).
    let gpu = default_gpu();
    let scene = Scene::large(Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    });
    let untiled = scene.plan(&gpu, &[], SMALL_VIEWPORT);
    assert!(untiled.tiled.is_none());
    let mut pipeline =
        pollster::block_on(Pipeline::new(&gpu, untiled, scene.upload(&gpu))).unwrap();
    pipeline.render(&gpu).unwrap();

    let limits = Limits {
        binding: SMALL_BINDING,
        ..Limits::of(&gpu)
    };
    let plan = scene.plan_within(&[], SMALL_VIEWPORT, &limits);
    assert!(plan.tiled.is_some());
    let highlights = plan.operations.iter().find(|op| op.id == "highlights");
    let mask = highlights.map(|op| (op.passes[0].entry_point, op.dispatches[0].len()));
    assert!(
        mask.is_some_and(|(entry_point, strips)| entry_point == "opposed_mask" && strips > 1),
        "{mask:?}"
    );
    let mut pipeline = pollster::block_on(pipeline.update(&gpu, plan)).unwrap();
    let timings = pipeline.render(&gpu).unwrap();
    let ran: Vec<&str> = timings.passes.iter().map(|(name, _)| *name).collect();
    assert_eq!(ran[0], "rawprepare");
    assert!(ran.contains(&"opposed_inpaint"), "{ran:?}");
    for statistic in [
        "opposed_mask",
        "opposed_dilate",
        "opposed_sums",
        "opposed_chroma",
    ] {
        assert!(!ran.contains(&statistic), "{statistic} ran: {ran:?}");
    }
    let restarted = pipeline.output().download(&gpu).unwrap();

    let plan = scene.plan_within(&[], SMALL_VIEWPORT, &limits);
    let mut fresh = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    fresh.render(&gpu).unwrap();
    let full = fresh.output().download(&gpu).unwrap();
    assert_eq!(restarted.len(), full.len());
    if let Some(i) = restarted
        .iter()
        .zip(&full)
        .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
    {
        panic!(
            "pixel {i} is {:?} after the rebuild, {:?} in a fresh render",
            restarted[i], full[i]
        );
    }
}

/// The forced binding: demosaic's image of the large scenes takes about 6 MB, their
/// float mosaics 1.6 MB, the viewport image 425 KB.
const SMALL_BINDING: u64 = 512 << 10;

/// The adapter, opened to bind at most `SMALL_BINDING` bytes of a buffer at once.
fn small_gpu() -> GpuContext {
    common::small_gpu(SMALL_BINDING)
}

const SMALL_VIEWPORT: Pipe = Pipe::Viewport {
    width: 200,
    height: 200,
};

/// The viewport of `scene` on a GPU binding `SMALL_BINDING` at once, in tiles, equals
/// the untiled viewport on the adapter as it is, bit for bit.
fn tiles_equal_the_whole(scene: &Scene) {
    tiles_equal_the_whole_with(scene, &[]);
}

/// [`tiles_equal_the_whole`] with `settings`; the tiles run no whole-image pass, so no
/// highlights, whose statistics run once over the whole mosaic.
fn tiles_equal_the_whole_with(scene: &Scene, settings: &[(&str, &str, f32)]) {
    let gpu = default_gpu();
    let untiled = scene.plan(&gpu, settings, SMALL_VIEWPORT);
    assert!(untiled.tiled.is_none());
    let whole = scene.fresh(&gpu, settings, SMALL_VIEWPORT);

    let small = small_gpu();
    let plan = scene.plan(&small, settings, SMALL_VIEWPORT);
    let tiled = plan.tiled.clone().expect("tiles on the small GPU");
    let tiles = plan.operations[tiled.clone()]
        .iter()
        .filter(|op| op.id == "downscale")
        .count();
    assert!(tiles > 4, "{tiles} tiles");
    let highlights = plan.operations[tiled]
        .iter()
        .filter(|op| op.id == "highlights")
        .count();
    assert_eq!(highlights, 0, "highlights in the tiles");
    assert!(plan.fits(&Limits::of(&small)));
    let banded = scene.fresh(&small, settings, SMALL_VIEWPORT);
    assert_eq!(banded.len(), whole.len());
    if let Some(i) = banded
        .iter()
        .zip(&whole)
        .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
    {
        panic!(
            "pixel {i} is {:?} in tiles, {:?} whole",
            banded[i], whole[i]
        );
    }
}

#[test]
fn a_tiled_bayer_viewport_equals_the_untiled_one() {
    tiles_equal_the_whole(&Scene::large(Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    }));
}

#[test]
fn a_tiled_x_trans_viewport_equals_the_untiled_one() {
    tiles_equal_the_whole(&Scene::large(Pattern {
        width: 6,
        height: 6,
        values: X_TRANS.to_vec(),
    }));
}

#[test]
fn a_tiled_viewport_restarts_where_the_change_does() {
    let gpu = small_gpu();
    let scene = Scene::large(Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    });
    let pipe = SMALL_VIEWPORT;
    let plan = scene.plan(&gpu, &[], pipe);
    let tiled = plan.tiled.clone().expect("tiles on the small GPU");
    let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu))).unwrap();
    assert_eq!(pipeline.render(&gpu).unwrap().passes[0].0, "rawprepare");

    // Exposure reads the viewport image, a cache point after the tiles.
    let exposure = ("exposure", "exposure", 0.5);
    pipeline = scene.change(&gpu, pipeline, &[exposure], pipe, "exposure");
    let saturation = |value| ("agx", "look_saturation", value);
    pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.2)],
        pipe,
        "exposure",
    );
    pipeline = scene.change(&gpu, pipeline, &[exposure, saturation(1.4)], pipe, "agx");
    // A raw-stage change before the tiles runs everything.
    // Camera reference: As shot applies the photo's own coefficients whatever the
    // stored ones, so a coefficient alone would change nothing.
    let red = ("temperature", "preset", CAMERA_REFERENCE);
    pipeline = scene.change(
        &gpu,
        pipeline,
        &[exposure, saturation(1.4), red],
        pipe,
        "rawprepare",
    );
    // The same tiles at a smaller viewport restart from the raw stage's output, a cache
    // point, since their images fit the buffers here; a tile that grew past them would
    // rebuild the pipeline instead.
    let smaller = Pipe::Viewport {
        width: 180,
        height: 180,
    };
    let settings = [exposure, saturation(1.4), red];
    let plan = scene.plan(&gpu, &settings, smaller);
    assert_eq!(plan.tiled, Some(tiled));
    let mut pipeline = pollster::block_on(pipeline.update(&gpu, plan)).unwrap();
    assert_eq!(pipeline.render(&gpu).unwrap().passes[0].0, "region");
    let restarted = pipeline.output().download(&gpu).unwrap();
    let full = scene.fresh(&gpu, &settings, smaller);
    assert!(
        restarted
            .iter()
            .zip(&full)
            .all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits))
    );
}

/// Renders `edits` in turn, as a drag sends them, on `gpu` at `pipe`, in one submission
/// and in chunks with the bound at nothing, every pass a chunk of its own and every pass
/// that takes row strips or bands cut into them (decision 112), and checks each render
/// in chunks equal to the one submission's bit for bit, in several chunks, its passes
/// timed as the one submission's are, and every pass it ran that can be cut ([`cuttable`])
/// cut; and the passes each render in chunks cut.
fn chunks_equal_one_submission(
    gpu: &GpuContext,
    scene: &Scene,
    pipe: Pipe,
    edits: &[&[(&str, &str, f32)]],
    tiled: bool,
) -> Vec<Vec<&'static str>> {
    let fresh = |chunking| {
        let plan = scene.plan(gpu, edits[0], pipe);
        assert_eq!(plan.tiled.is_some(), tiled);
        let built = Pipeline::new(gpu, plan, scene.upload(gpu));
        let mut pipeline = pollster::block_on(built).unwrap();
        pipeline.set_chunking(chunking);
        pipeline
    };
    let mut whole = fresh(Chunking::Whole);
    let mut chunked = fresh(Chunking::Bounded(0.0));
    let mut strips = Vec::new();
    for (n, settings) in edits.iter().enumerate() {
        if n > 0 {
            let update = |pipeline: Pipeline| {
                let plan = scene.plan(gpu, settings, pipe);
                pollster::block_on(pipeline.update(gpu, plan)).unwrap()
            };
            (whole, chunked) = (update(whole), update(chunked));
        }
        let one = whole.render(gpu).unwrap();
        assert_eq!(whole.chunks(), 1);
        let cut = chunked.render(gpu).unwrap();
        assert!(
            chunked.chunks() > 1,
            "{settings:?}: {} chunk",
            chunked.chunks()
        );
        let passes: Vec<&str> = (chunked.cut().iter()).map(|&(pass, _)| pass).collect();
        let ran: Vec<&str> = cut.passes.iter().map(|&(name, _)| name).collect();
        let can = cuttable(chunked.plan());
        let expected: Vec<&str> = (ran.iter().copied())
            .filter(|name| can.contains(name))
            .collect();
        // Every one where the timer has the slots for their strips, else those that fit.
        if tiled {
            let none = !expected.is_empty() && passes.is_empty();
            assert!(!none, "{settings:?}: none cut of {expected:?}");
            assert!(
                passes.iter().all(|pass| expected.contains(pass)),
                "{settings:?}: {passes:?}"
            );
        } else {
            assert_eq!(passes, expected, "{settings:?}: the passes cut");
        }
        strips.push(passes);
        let names = |timings: &Timings| -> Vec<(&str, bool)> {
            (timings.passes.iter())
                .map(|&(name, ms)| (name, ms.is_finite()))
                .collect()
        };
        assert_eq!(names(&cut), names(&one), "{settings:?}");
        let expected = whole.output().download(gpu).unwrap();
        let actual = chunked.output().download(gpu).unwrap();
        assert_eq!(actual.len(), expected.len());
        if let Some(i) = actual
            .iter()
            .zip(&expected)
            .position(|(a, b)| a.map(f32::to_bits) != b.map(f32::to_bits))
        {
            panic!(
                "{settings:?}: pixel {i} is {:?} in chunks, {:?} in one submission",
                actual[i], expected[i]
            );
        }
    }
    strips
}

/// A drag's edits with the tone equalizer and the colour equalizer, its guided filter on,
/// planned: the first render, exposure before both twice, the edit cache capturing then
/// restoring its input, then each equalizer's own control.
fn equalized_drag(scene: &Scene, gpu: &GpuContext, pipe: Pipe, tiled: bool) {
    let tone = |ev| ("toneequal", "shadows", ev);
    let colour = |saturation| ("colorequal", "sat_red", saturation);
    let exposure = |ev| ("exposure", "exposure", ev);
    let edits: [&[(&str, &str, f32)]; 5] = [
        &[tone(0.5), colour(1.3)],
        &[tone(0.5), colour(1.3), exposure(0.4)],
        &[tone(0.5), colour(1.3), exposure(0.6)],
        &[tone(0.9), colour(1.3), exposure(0.6)],
        &[tone(0.9), colour(1.6), exposure(0.6)],
    ];
    chunks_equal_one_submission(gpu, scene, pipe, &edits, tiled);
}

fn bayer() -> Pattern<u32> {
    Pattern {
        width: 2,
        height: 2,
        values: vec![0, 1, 1, 2],
    }
}

fn x_trans() -> Pattern<u32> {
    Pattern {
        width: 6,
        height: 6,
        values: X_TRANS.to_vec(),
    }
}

#[test]
fn a_bayer_render_at_fit_in_chunks_equals_one_submission() {
    let gpu = default_gpu();
    equalized_drag(&Scene::small(), &gpu, VIEWPORT, false);
    equalized_drag(&Scene::large(bayer()), &gpu, SMALL_VIEWPORT, false);
}

#[test]
fn an_x_trans_render_at_fit_in_chunks_equals_one_submission() {
    let gpu = default_gpu();
    equalized_drag(&Scene::large(x_trans()), &gpu, SMALL_VIEWPORT, false);
}

/// A new plan's first render has no pass times: a plan of many small tiles groups its
/// passes by their size, so its first frame is a few submissions, where a chunk for every
/// pass made it thousands (decision 112), and the frame is the same.
#[test]
fn a_new_tiled_plan_s_first_render_groups_its_untimed_passes() {
    let gpu = small_gpu();
    let scene = Scene::large(bayer());
    let first = |chunking| {
        let plan = scene.plan(&gpu, &[("exposure", "exposure", 0.4)], SMALL_VIEWPORT);
        assert!(plan.tiled.is_some());
        let mut pipeline = pollster::block_on(Pipeline::new(&gpu, plan, scene.upload(&gpu)))
            .expect("the pipeline builds");
        pipeline.set_chunking(chunking);
        pipeline.render(&gpu).expect("the first render");
        let output = pipeline.output().download(&gpu).expect("the frame");
        (pipeline.chunks(), output)
    };
    // The bound at nothing is a chunk for every pass, the count of them.
    let (passes, alone) = first(Chunking::Bounded(0.0));
    let (grouped, frame) = first(Chunking::Bounded(CHUNK_BOUND));
    assert!(passes > 8, "{passes} passes");
    assert!(
        grouped >= 1 && grouped * 4 <= passes,
        "{grouped} of {passes}"
    );
    assert!(
        frame
            .iter()
            .zip(&alone)
            .all(|(a, b)| a.map(f32::to_bits) == b.map(f32::to_bits))
    );
}

/// The passes of `plan` a live render can cut into row strips, by their labels: those
/// that take strips or bands (`Pass::strips`, `Pass::bands`), dispatched once binding
/// their images whole, over more rows than one strip keeps (decision 112).
fn cuttable(plan: &Plan) -> Vec<&'static str> {
    let mut passes = Vec::new();
    for op in &plan.operations {
        for (index, pass) in op.passes.iter().enumerate() {
            if let Some([rows, granularity]) = op.cuttable_rows(index)
                && rows > granularity
            {
                passes.push(match pass.entry_point {
                    "main" => op.id,
                    entry_point => entry_point,
                });
            }
        }
    }
    passes
}

/// `temperature`'s As shot, its `preset` index.
const AS_SHOT: f32 = apertrust_operations::temperature::AS_SHOT as f32;

/// The viewport at 100%: a photo no larger than it, every operation at scale 1.
const FULL: Pipe = Pipe::Viewport {
    width: 1024,
    height: 1024,
};

/// A white balance drag: the first render, then each step running the raw stage again,
/// timed by the render before, then exposure alone after it, as the release of another
/// tool's drag; and the passes each render in chunks cut ([`chunks_equal_one_submission`]).
/// Each step switches between As shot and Camera reference, since As shot applies the
/// photo's own coefficients whatever the stored ones.
fn white_balance_drag(
    scene: &Scene,
    gpu: &GpuContext,
    pipe: Pipe,
    tiled: bool,
) -> Vec<Vec<&'static str>> {
    let preset = |value| ("temperature", "preset", value);
    let (reference, as_shot) = (preset(CAMERA_REFERENCE), preset(AS_SHOT));
    let edits: [&[(&str, &str, f32)]; 4] = [
        &[reference],
        &[as_shot],
        &[reference],
        &[reference, ("exposure", "exposure", 0.5)],
    ];
    chunks_equal_one_submission(gpu, scene, pipe, &edits, tiled)
}

/// The passes past the bound cut into row strips: Bayer (PPG and RCD) and X-Trans
/// (Markesteijn), even and odd sides, at Fit and at 100%, equal to one submission bit for
/// bit. The first render's passes have the times their sizes give them and the steps
/// after it their last, so each is cut, every pass that takes strips or bands: the raw
/// stage's, demosaic's and at Fit the downscale's; the last runs no raw stage and no
/// pass that can be cut.
#[test]
fn a_render_in_row_strips_equals_one_submission() {
    let gpu = default_gpu();
    let scenes = [
        ("small Bayer", Scene::small(), VIEWPORT),
        ("large Bayer", Scene::large(bayer()), SMALL_VIEWPORT),
        ("large X-Trans", Scene::large(x_trans()), SMALL_VIEWPORT),
        ("odd Bayer", Scene::odd(bayer()), VIEWPORT),
        ("odd X-Trans", Scene::odd(x_trans()), VIEWPORT),
    ];
    for (name, scene, fit) in &scenes {
        for (view, pipe) in [("Fit", *fit), ("100%", FULL)] {
            let cut = white_balance_drag(scene, &gpu, pipe, false);
            let [steps @ .., last] = cut.as_slice() else {
                unreachable!()
            };
            // The raw stage's, demosaic's and the downscale's passes among them.
            let demosaic = if name.contains("X-Trans") {
                ["xt_initial", "xt_yuv"]
            } else {
                ["ppg_green", "rcd_write"]
            };
            for passes in steps {
                for pass in ["rawprepare", "temperature"].iter().chain(&demosaic) {
                    assert!(passes.contains(pass), "{name} at {view}: {pass} in {cut:?}");
                }
                let downscale = passes.contains(&"downscale");
                assert_eq!(downscale, view == "Fit", "{name} at {view}: {cut:?}");
            }
            assert!(last.is_empty(), "{name} at {view}: {cut:?}");
        }
    }
}

/// A tiled viewport in chunks equals one submission. On a GPU that binds less, a white
/// balance drag keeps the plan's strips of the raw stage and each tile's copy of the rows
/// it needs, which bind windows (decision 14), and cuts the tiles' passes that take bands,
/// demosaic's and the downscale's, while the timer has slots for their strips (decision
/// 112).
#[test]
fn a_tiled_viewport_in_chunks_equals_one_submission() {
    let gpu = small_gpu();
    equalized_drag(&Scene::large(bayer()), &gpu, SMALL_VIEWPORT, true);
    equalized_drag(&Scene::large(x_trans()), &gpu, SMALL_VIEWPORT, true);
    for scene in [Scene::large(bayer()), Scene::large(x_trans())] {
        white_balance_drag(&scene, &gpu, SMALL_VIEWPORT, true);
    }
}
