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

//! `apertrust-golden white-balance-measure` (decision 156; `docs/testing.md`): White
//! balance's light estimate measured on Cube++'s raws against the light each photo's
//! SpyderCube measured, as the angular error between the two in camera RGB, beside the
//! camera's as-shot light, grey-world as built and the neutral area found and picked.
//!
//! Each raw is decoded through `apertrust-raw` and rawprepare runs on the GPU, as it gives
//! temperature its input; everything after it is counted on the CPU, `chroma_grid` by its
//! CPU reference ([`chroma_grid::reference`]), with the SpyderCube masked out as the set
//! directs: the bottom-right 2000 × 1400 photosites of the declared image, the 1000 × 700
//! its SimpleCube++ crops from its images of one pixel a Bayer cell.
//!
//! - **As shot:** the camera's coefficients, as temperature's defaults hold them.
//! - **Grey-world as built:** White balance's picker, `spot`, over its default area, 2 %
//!   to 98 % of the photo each way: each colour's mean over the area's photosites, the
//!   SpyderCube's left out, made neutral as its pick makes it.
//! - **The estimator:** [`light_estimate::estimate`] on the count. Where it gives
//!   `NoEstimate` nothing is written, so the photo keeps its as-shot light, and its error
//!   is as-shot's; how many is reported apart.
//! - **The neutral area found and picked:** the photo in [`REGIONS`] that keep their place;
//!   a region is grey where at least [`GREY_SHARE`] of its counted weight lies within
//!   [`GREY_REACH`] of the estimator's grey; the largest rectangle of grey regions; and the
//!   picker's mean over it, the SpyderCube's photosites left out. Where the estimator gives
//!   nothing, or no region is grey, it is as-shot's, as for the estimator.
//!
//! The CPU's count is checked against the GPU's on the first photos ([`check_gpu_counts`]):
//! the session's own `chroma_grid`, as the app asks it, on the same raw unmasked.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, bail, ensure};
use apertrust_color::light_estimate::{self, Counts, Estimate, LightEstimate};
use apertrust_color::white_balance::Matrices;
use apertrust_engine::compute::GpuImage;
use apertrust_engine::edit::{self, Edit};
use apertrust_engine::gpu::GpuContext;
use apertrust_engine::picker::{DEFAULT_AREA, pixels};
use apertrust_engine::pipeline::{self, Instance, Pipe, Pipeline};
use apertrust_engine::session::{Command, Event, ReadoutId, Session, ViewOptions};
use apertrust_operations::temperature::chroma_grid::{self, CHROMA_GRID, Cells, WORDS};
use apertrust_plugin::{Camera, Format, ImageContext, ImageDesc, ReadoutValue};

/// The SpyderCube's corner masked, photosites across and down from the declared image's
/// bottom-right corner: SimpleCube++'s 1000 × 700 of a Bayer cell a pixel.
pub const CUBE: [u32; 2] = [2000, 1400];
/// The neutral area's regions across and down, over the mosaic: about 216 photosites
/// square on the set's 18 MP raws. It, the reach and the share are the best of the few
/// tried on the subset's tuning half (`docs/testing.md`), none bringing the area near the
/// estimator.
pub const REGIONS: [u32; 2] = [24, 16];
/// A cell is grey under the estimator's light within this distance of its grey, in `ln`
/// of a ratio: the estimator's own reach, three of its σ.
pub const GREY_REACH: f64 = 3.0 * light_estimate::SIGMA;
/// A region is grey where this share of its counted weight is.
pub const GREY_SHARE: f64 = 0.3;
/// How long the GPU check waits for the session's reading.
const WAIT: Duration = Duration::from_secs(600);

/// A photo of the subset: its id, scene and measured light.
#[derive(Debug, Clone)]
pub struct Photo {
    pub id: String,
    /// `properties.csv`'s scene: night where its `daytime` says so, else its `place`,
    /// indoor, outdoor or unknown.
    pub scene: String,
    /// `gt.csv`'s `mean` light, `r + g + b = 1`.
    pub light: [f64; 3],
}

impl Photo {
    /// Its raw under `dir`.
    pub fn raw(&self, dir: &Path) -> PathBuf {
        dir.join("CR2").join(format!("{}.CR2", self.id))
    }

    /// Whether it is in the held-out half, an id ending in an odd digit.
    pub fn held_out(&self) -> bool {
        self.id
            .bytes()
            .last()
            .is_some_and(|digit| (digit - b'0') % 2 == 1)
    }
}

/// The subset in `dir`, as `tools/fetch-cube-plus-plus.py` leaves it: the photos its
/// `files.txt` lists, with their lights from `gt.csv` and their scenes from
/// `properties.csv`.
pub fn photos(dir: &Path) -> Result<Vec<Photo>> {
    let read = |name: &str| {
        std::fs::read_to_string(dir.join(name)).with_context(|| {
            format!(
                "{} not found: run tools/fetch-cube-plus-plus.py",
                dir.join(name).display()
            )
        })
    };
    let lights = table(&read("gt.csv")?, &["mean_r", "mean_g", "mean_b"])?;
    let scenes = table(&read("properties.csv")?, &["daytime", "place"])?;
    let list = read("files.txt")?;
    let ids = list
        .lines()
        .filter_map(|line| line.split_whitespace().next());
    ids.map(|id| {
        let light = lights
            .get(id)
            .with_context(|| format!("{id}: not in gt.csv"))?;
        let scene = scenes
            .get(id)
            .with_context(|| format!("{id}: not in properties.csv"))?;
        let light: Vec<f64> = (light.iter())
            .map(|value| {
                value
                    .parse()
                    .with_context(|| format!("{id}: no mean light"))
            })
            .collect::<Result<_>>()?;
        let scene = match scene[0].as_str() {
            "night" => "night".to_owned(),
            _ => scene[1].clone(),
        };
        Ok(Photo {
            id: id.to_owned(),
            scene,
            light: [light[0], light[1], light[2]],
        })
    })
    .collect()
}

/// The `columns` of a CSV `text` by its first column, its header naming them.
fn table(text: &str, columns: &[&str]) -> Result<HashMap<String, Vec<String>>> {
    let mut lines = text.lines();
    let header = fields(lines.next().context("an empty table")?);
    let at: Vec<usize> = (columns.iter())
        .map(|name| {
            (header.iter().position(|field| field == name))
                .with_context(|| format!("no column {name}"))
        })
        .collect::<Result<_>>()?;
    Ok(lines
        .map(fields)
        .filter(|row| row.len() == header.len())
        .map(|row| (row[0].clone(), at.iter().map(|&i| row[i].clone()).collect()))
        .collect())
}

/// A CSV line's fields, a quoted one's commas its own.
fn fields(line: &str) -> Vec<String> {
    let (mut fields, mut field, mut quoted) = (Vec::new(), String::new(), false);
    for c in line.trim_end_matches('\r').chars() {
        match c {
            '"' => quoted = !quoted,
            ',' if !quoted => fields.push(std::mem::take(&mut field)),
            _ => field.push(c),
        }
    }
    fields.push(field);
    fields
}

/// A photo's lights, each in camera RGB, its scale arbitrary; `None` where nothing is
/// written, which leaves the photo's as-shot light.
#[derive(Debug, Clone, Copy)]
pub struct Lights {
    pub as_shot: [f64; 3],
    pub grey_world: [f64; 3],
    pub estimate: Option<[f64; 3]>,
    pub area: Option<[f64; 3]>,
    /// What the estimator found, its Temperature, Tint and share among them.
    pub found: Option<Estimate>,
}

/// A photo's angular errors, in degrees, against its measured light: the estimator's and
/// the neutral area's as-shot's where they write nothing.
#[derive(Debug, Clone, Copy)]
pub struct Errors {
    pub as_shot: f64,
    pub grey_world: f64,
    pub estimate: f64,
    pub area: f64,
    /// Whether the estimator gave `NoEstimate`.
    pub no_estimate: bool,
    /// Whether the neutral area found none.
    pub no_area: bool,
}

impl Errors {
    /// `lights`' errors against `measured`.
    pub fn of(lights: &Lights, measured: [f64; 3]) -> Self {
        let error = |light| angle(light, measured);
        let as_shot = error(lights.as_shot);
        Self {
            as_shot,
            grey_world: error(lights.grey_world),
            estimate: lights.estimate.map_or(as_shot, error),
            area: lights.area.map_or(as_shot, error),
            no_estimate: lights.estimate.is_none(),
            no_area: lights.area.is_none(),
        }
    }
}

/// The angle between two lights, in degrees.
pub fn angle(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot: f64 = a.iter().zip(b).map(|(a, b)| a * b).sum();
    let norm = |v: [f64; 3]| v.iter().map(|c| c * c).sum::<f64>().sqrt();
    (dot / (norm(a) * norm(b)))
        .clamp(-1.0, 1.0)
        .acos()
        .to_degrees()
}

/// A raw as rawprepare gives it to temperature: its mosaic, black subtracted and scaled
/// so white is 1, and what describes it.
pub struct Prepared {
    pub image: ImageContext,
    pub desc: ImageDesc,
    pub values: Vec<f32>,
}

impl Prepared {
    /// The raw at `path`, decoded and run through the operations before temperature on a
    /// default edit, on `gpu`.
    pub fn of(gpu: &GpuContext, path: &Path) -> Result<Self> {
        let raw = apertrust_raw::decode_file(path)?;
        let image = apertrust_engine::raw::image_context(&raw);
        let instances = edit::instances(
            &Edit::default(),
            apertrust_operations::OPERATIONS,
            apertrust_tools::TOOLS,
            &image,
        )
        .all()?;
        let before: Vec<Instance> = (instances.into_iter())
            .take_while(|instance| instance.operation.manifest().id != "temperature")
            .map(|instance| {
                let params = (instance.operation.schema())
                    .resolve_over(&instance.operation.defaults(&image), &instance.params)?;
                Ok(Instance { params, ..instance })
            })
            .collect::<Result<_>>()?;
        let input: GpuImage =
            apertrust_engine::raw::upload(gpu, &raw).context("not a 16-bit mosaic")??;
        let limits = pipeline::Limits::of(gpu);
        let plan = pipeline::plan(&before, &image, input.desc(), Pipe::Export, &limits)?;
        let mut pipeline = pollster::block_on(Pipeline::new(gpu, plan, input))?;
        pipeline.render(gpu)?;
        let output = pipeline.output();
        let desc = output.desc();
        ensure!(
            desc.format == Format::Mosaic,
            "temperature's input is no mosaic"
        );
        let values = output.download_mosaic(gpu)?;
        Ok(Self {
            image,
            desc,
            values,
        })
    }

    fn camera(&self) -> Result<&Camera> {
        self.image.camera.as_ref().context("not a raw")
    }

    /// Its cells, as `chroma_grid` counts them.
    fn cells(&self) -> Result<Cells> {
        let cfa = self.camera()?.cfa.as_ref();
        Cells::of(&self.desc, cfa).context("no cells: not a three-colour mosaic")
    }

    /// Whether the photosite at (x, y) of the mosaic is the SpyderCube's corner.
    fn masked(&self, x: u32, y: u32) -> bool {
        let Some(camera) = self.image.camera.as_ref() else {
            return false;
        };
        let [left, top, width, height] = camera.declared;
        let [ox, oy] = self.desc.sensor_origin;
        ox + x + CUBE[0] >= left + width && oy + y + CUBE[1] >= top + height
    }

    /// The colour of the photosite at (x, y) of the mosaic: 0 red, 1 green, 2 blue.
    fn colour(&self, cfa: &apertrust_plugin::Pattern<u32>, x: u32, y: u32) -> usize {
        let [sx, sy] = [
            self.desc.sensor_origin[0] + x,
            self.desc.sensor_origin[1] + y,
        ];
        cfa.values[((sy % cfa.height) * cfa.width + sx % cfa.width) as usize] as usize
    }

    /// The picker's mean over the box `[left, top, right, bottom)` of the mosaic, each
    /// colour's over its photosites, the SpyderCube's left out.
    fn picked(&self, [left, top, right, bottom]: [u32; 4]) -> Result<[f64; 3]> {
        let cfa = self.camera()?.cfa.as_ref().context("no colour filter")?;
        let (mut sums, mut counts) = ([0.0f64; 3], [0u64; 3]);
        for y in top..bottom {
            for x in left..right {
                if self.masked(x, y) {
                    continue;
                }
                let c = self.colour(cfa, x, y);
                sums[c] += f64::from(self.values[(y * self.desc.width + x) as usize]);
                counts[c] += 1;
            }
        }
        ensure!(!counts.contains(&0), "an area with a colour missing");
        Ok([0, 1, 2].map(|c| sums[c] / counts[c] as f64))
    }

    /// The default area's box on the mosaic, as the engine's picker makes it.
    fn default_area(&self) -> Result<[u32; 4]> {
        let camera = self.camera()?;
        let [left, top, right, bottom] =
            pixels(DEFAULT_AREA, [self.image.width, self.image.height]).context("no area")?;
        let corner =
            [0, 1].map(|a| i64::from(self.desc.sensor_origin[a]) - i64::from(camera.declared[a]));
        let held = |v: u32, a: usize, side: u32| {
            (i64::from(v) - corner[a]).clamp(0, i64::from(side)) as u32
        };
        Ok([
            held(left, 0, self.desc.width),
            held(top, 1, self.desc.height),
            held(right, 0, self.desc.width),
            held(bottom, 1, self.desc.height),
        ])
    }

    /// The counts `chroma_grid`'s reference makes, the SpyderCube masked where `mask`.
    pub fn counted(&self, mask: bool) -> Result<Vec<u32>> {
        let cells = self.cells()?;
        if !mask {
            return Ok(chroma_grid::reference(&cells, &self.values));
        }
        let mut values = self.values.clone();
        for y in 0..self.desc.height {
            for x in 0..self.desc.width {
                if self.masked(x, y) {
                    // Below near black, so the cell is left out.
                    values[(y * self.desc.width + x) as usize] = 0.0;
                }
            }
        }
        Ok(chroma_grid::reference(&cells, &values))
    }

    /// The camera's matrices, through which the estimator searches.
    fn matrices(&self) -> Result<Matrices> {
        let matrix = self.camera()?.xyz_to_camera.context("no colour matrix")?;
        Ok(Matrices::camera(&matrix))
    }

    /// Every light this photo gives, the SpyderCube masked.
    pub fn lights(&self) -> Result<Lights> {
        let camera = self.camera()?;
        let as_shot = apertrust_color::as_shot_coefficients(
            camera.white_balance.as_deref(),
            camera.xyz_to_camera.as_ref(),
            camera
                .white_balance_presets
                .first()
                .map(|preset| &preset.channels),
        );
        let as_shot = light_of([0, 1, 2].map(|c| f64::from(as_shot[c])));
        let grey_world = light_of(pick(self.picked(self.default_area()?)?));
        let words = self.counted(true)?;
        let grid = chroma_grid::grid(&words).context("counts")?;
        let found = estimated(&grid, &self.matrices()?);
        let estimate = found.map(|found| found.coefficients);
        let area = match estimate {
            Some(coefficients) => self
                .neutral_area(coefficients)?
                .map(|area| self.picked(area).map(pick).map(light_of))
                .transpose()?,
            None => None,
        };
        Ok(Lights {
            as_shot,
            grey_world,
            estimate: estimate.map(light_of),
            area,
            found,
        })
    }

    /// The neutral area under the light `coefficients` neutralise: the largest rectangle
    /// of [`REGIONS`] whose counted weight is mostly grey, as a box of the mosaic; `None`
    /// where no region is.
    fn neutral_area(&self, coefficients: [f64; 3]) -> Result<Option<[u32; 4]>> {
        let cells = self.cells()?;
        let grey = [coefficients[0].ln(), coefficients[2].ln()];
        let [across, down] = REGIONS;
        let (mut weight, mut near) = (
            vec![0u64; (across * down) as usize],
            vec![0u64; (across * down) as usize],
        );
        let [counted_across, counted_down] = cells.counted();
        for at in (0..counted_down).flat_map(|y| (0..counted_across).map(move |x| [x, y])) {
            let Some((first, _)) = cells.values(at).next() else {
                continue;
            };
            let (x, y) = (
                first as u32 % self.desc.width,
                first as u32 / self.desc.width,
            );
            if self.masked(x, y) {
                continue;
            }
            let Some(means) = cells.means(&self.values, at) else {
                continue;
            };
            let Some((_, w)) = chroma_grid::bin(means) else {
                continue;
            };
            let [r, g, b] = means.map(f64::from);
            let region =
                ((y * down / self.desc.height) * across + x * across / self.desc.width) as usize;
            weight[region] += u64::from(w);
            let (du, dv) = ((g / r).ln() - grey[0], (g / b).ln() - grey[1]);
            if du * du + dv * dv <= GREY_REACH * GREY_REACH {
                near[region] += u64::from(w);
            }
        }
        let grey: Vec<bool> = (weight.iter().zip(&near))
            .map(|(&w, &n)| w > 0 && n as f64 >= GREY_SHARE * w as f64)
            .collect();
        Ok(largest_rectangle(&grey, REGIONS).map(|[l, t, r, b]| {
            let at = |i: u32, side: u32, n: u32| i * side / n;
            [
                at(l, self.desc.width, across),
                at(t, self.desc.height, down),
                at(r, self.desc.width, across),
                at(b, self.desc.height, down),
            ]
        }))
    }
}

/// The largest rectangle of `cells`, `size` of them row by row, every one true: left,
/// top, right and bottom, right and bottom exclusive; the first of the largest from the
/// top left. `None` where none is true.
pub fn largest_rectangle(cells: &[bool], [across, down]: [u32; 2]) -> Option<[u32; 4]> {
    let mut heights = vec![0u32; across as usize];
    let mut best: Option<(u32, [u32; 4])> = None;
    for y in 0..down {
        for x in 0..across {
            let h = &mut heights[x as usize];
            *h = if cells[(y * across + x) as usize] {
                *h + 1
            } else {
                0
            };
        }
        // Each column's run up to this row, widened while its neighbours are as tall.
        for x in 0..across {
            let h = heights[x as usize];
            if h == 0 {
                continue;
            }
            let mut left = x;
            while left > 0 && heights[left as usize - 1] >= h {
                left -= 1;
            }
            let mut right = x + 1;
            while right < across && heights[right as usize] >= h {
                right += 1;
            }
            let area = (right - left) * h;
            if best.is_none_or(|(most, _)| area > most) {
                best = Some((area, [left, y + 1 - h, right, y + 1]));
            }
        }
    }
    best.map(|(_, rectangle)| rectangle)
}

/// The coefficients White balance's pick writes from an area's means: darktable's
/// `color_picker_apply`, each `1 / m`, or 1 where `m` is 0.001 or below, over green's,
/// held to 0 to 8.
fn pick(means: [f64; 3]) -> [f64; 3] {
    let inverse = |m: f64| if m > 0.001 { 1.0 / m } else { 1.0 };
    let green = inverse(means[1]);
    means.map(|m| (inverse(m) / green).clamp(0.0, 8.0))
}

/// The light coefficients neutralise, in camera RGB.
fn light_of(coefficients: [f64; 3]) -> [f64; 3] {
    coefficients.map(|c| 1.0 / c)
}

/// The estimator's light on `grid`; `None` for `NoEstimate`.
fn estimated(grid: &apertrust_plugin::Grid, matrices: &Matrices) -> Option<Estimate> {
    let counts = Counts {
        counts: &grid.counts,
        range: grid.range,
        size: grid.size,
        cells: grid.cells,
    };
    match light_estimate::estimate(&counts, matrices) {
        LightEstimate::Estimate(estimate) => Some(estimate),
        LightEstimate::NoEstimate => None,
    }
}

/// The median, mean, best quarter's mean and worst quarter's mean of `errors`.
pub fn statistics(errors: &[f64]) -> [f64; 4] {
    let mut sorted = errors.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    if n == 0 {
        return [f64::NAN; 4];
    }
    let median = if n % 2 == 1 {
        sorted[n / 2]
    } else {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    };
    let mean = |values: &[f64]| values.iter().sum::<f64>() / values.len() as f64;
    let quarter = (n / 4).max(1);
    [
        median,
        mean(&sorted),
        mean(&sorted[..quarter]),
        mean(&sorted[n - quarter..]),
    ]
}

/// Prints the table of `measured`, each photo with its camera and errors: every method's
/// statistics overall, per camera and per scene.
pub fn print_table(measured: &[(&Photo, String, Errors)]) {
    let groups: Vec<(String, Vec<&Errors>)> = {
        let mut groups = vec![(
            "all".to_owned(),
            measured.iter().map(|(_, _, e)| e).collect(),
        )];
        let mut keys: Vec<String> = (measured.iter())
            .map(|(_, camera, _)| camera.clone())
            .collect();
        let mut scenes: Vec<String> = measured
            .iter()
            .map(|(photo, _, _)| photo.scene.clone())
            .collect();
        keys.sort();
        keys.dedup();
        scenes.sort();
        scenes.dedup();
        for camera in keys {
            let of = (measured.iter())
                .filter(|(_, c, _)| *c == camera)
                .map(|(_, _, e)| e)
                .collect();
            groups.push((camera, of));
        }
        for scene in scenes {
            let of = (measured.iter())
                .filter(|(photo, _, _)| photo.scene == scene)
                .map(|(_, _, e)| e)
                .collect();
            groups.push((scene, of));
        }
        groups
    };
    println!(
        "{:<16} {:<22} {:>5} {:>8} {:>8} {:>9} {:>10}",
        "photos", "light", "n", "median", "mean", "best 25%", "worst 25%"
    );
    for (name, errors) in groups {
        let methods: [(&str, Vec<f64>); 5] = [
            ("as shot", errors.iter().map(|e| e.as_shot).collect()),
            (
                "grey-world as built",
                errors.iter().map(|e| e.grey_world).collect(),
            ),
            ("estimator", errors.iter().map(|e| e.estimate).collect()),
            (
                "estimator, estimated",
                (errors.iter().filter(|e| !e.no_estimate))
                    .map(|e| e.estimate)
                    .collect(),
            ),
            ("neutral area", errors.iter().map(|e| e.area).collect()),
        ];
        for (method, values) in methods {
            let [median, mean, best, worst] = statistics(&values);
            println!(
                "{name:<16} {method:<22} {:>5} {median:>8.2} {mean:>8.2} {best:>9.2} {worst:>10.2}",
                values.len()
            );
        }
        let none = errors.iter().filter(|e| e.no_estimate).count();
        let no_area = errors.iter().filter(|e| e.no_area).count();
        println!("{name:<16} NoEstimate {none}, no neutral area {no_area}");
    }
}

/// `chroma_grid` as the session counts it on the GPU for `paths`, against its CPU
/// reference on the same mosaic, unmasked: the bins whose counts differ, the weight they
/// move, and the estimates from each. Fails where an estimate differs.
pub fn check_gpu_counts(gpu: &GpuContext, paths: &[PathBuf]) -> Result<()> {
    if paths.is_empty() {
        return Ok(());
    }
    let (wake, wakes) = std::sync::mpsc::channel();
    let session = Session::start(
        gpu.clone(),
        apertrust_operations::OPERATIONS,
        apertrust_tools::TOOLS,
        apertrust_base::program!().version,
        ViewOptions::default(),
        None,
        move || {
            let _ = wake.send(());
        },
    );
    session.send(Command::Resize {
        width: 1024,
        height: 1024,
    });
    session.send(Command::Readouts(vec![ReadoutId {
        tool: "white_balance".to_owned(),
        readout: CHROMA_GRID.to_owned(),
    }]));
    for path in paths {
        let open = session.send(Command::Open(path.clone()));
        let deadline = Instant::now() + WAIT;
        let grid = loop {
            ensure!(Instant::now() < deadline, "{}: no reading", path.display());
            let _ = wakes.recv_timeout(Duration::from_millis(200));
            let read = session.events().into_iter().find_map(|event| match event {
                Event::Readout(reading) if reading.through >= open => match reading.value {
                    Some(ReadoutValue::Grid(grid)) => Some(Ok(grid)),
                    _ => None,
                },
                Event::Failed(error) => Some(Err(
                    anyhow::Error::new(error).context(path.display().to_string())
                )),
                _ => None,
            });
            if let Some(grid) = read {
                break grid?;
            }
        };
        let prepared = Prepared::of(gpu, path)?;
        let words = prepared.counted(false)?;
        let reference = chroma_grid::grid(&words).context("counts")?;
        let moved = (grid.counts.iter().zip(&reference.counts))
            .filter(|(a, b)| a != b)
            .count();
        let by: u64 = (grid.counts.iter().zip(&reference.counts))
            .map(|(&a, &b)| u64::from(a.abs_diff(b)))
            .sum();
        let total: u64 = reference.counts.iter().map(|&w| u64::from(w)).sum();
        let matrices = prepared.matrices()?;
        let (gpu_light, cpu_light) = (
            estimated(&grid, &matrices),
            estimated(&reference, &matrices),
        );
        let differ = match (gpu_light, cpu_light) {
            (Some(a), Some(b)) => angle(light_of(a.coefficients), light_of(b.coefficients)),
            (None, None) => 0.0,
            _ => f64::INFINITY,
        };
        println!(
            "gpu check {}: {} and {} cells counted, {moved} of {} bins moved by {by} of {total}, \
             the estimates {differ:.4}° apart",
            path.display(),
            grid.cells,
            reference.cells,
            WORDS - 1,
        );
        if differ > 0.01 {
            bail!("{}: the GPU's estimate is not the CPU's", path.display());
        }
    }
    Ok(())
}

/// Which photos of the subset a run measures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, clap::ValueEnum)]
pub enum Half {
    /// Ids ending in an even digit, on which the starting values are tried.
    Tuning,
    /// Ids ending in an odd digit, on which a value tried is judged.
    HeldOut,
}

/// The subset's folder: `APERTRUST_CUBE_PLUS_PLUS`, or `test-images/cube-plus-plus`,
/// where `tools/fetch-cube-plus-plus.py` puts it.
pub fn default_dir() -> PathBuf {
    std::env::var_os("APERTRUST_CUBE_PLUS_PLUS").map_or_else(
        || PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../test-images/cube-plus-plus"),
        PathBuf::from,
    )
}

/// `white-balance-measure`: the photos of `dir`, those of `images` or of `half` alone
/// where given, the first `check_gpu` of them counted on the GPU too, each measured and
/// printed, then the table.
pub fn run(dir: &Path, images: &[String], half: Option<Half>, check_gpu: usize) -> Result<()> {
    let photos: Vec<Photo> = (photos(dir)?.into_iter())
        .filter(|photo| images.is_empty() || images.contains(&photo.id))
        .filter(|photo| half.is_none_or(|half| photo.held_out() == (half == Half::HeldOut)))
        .collect();
    ensure!(!photos.is_empty(), "no photos to measure");
    let gpu = pollster::block_on(GpuContext::new(
        &apertrust_engine::gpu::GpuOptions::default(),
    ))?;
    let checked: Vec<PathBuf> = photos.iter().take(check_gpu).map(|p| p.raw(dir)).collect();
    check_gpu_counts(&gpu, &checked)?;
    let mut measured = Vec::new();
    for photo in &photos {
        let prepared = Prepared::of(&gpu, &photo.raw(dir)).with_context(|| photo.id.clone())?;
        let camera = prepared.camera()?.model.clone();
        let lights = prepared.lights()?;
        let errors = Errors::of(&lights, photo.light);
        // The measured light and the one found in White balance's Temperature and Tint.
        let [t, tint] =
            (prepared.matrices()?).temperature_tint(photo.light.map(|c| photo.light[1] / c));
        let found = lights.found.map_or_else(
            || "NoEstimate".to_owned(),
            |found| {
                format!(
                    "{:.0} K, tint {:.3}, share {:.3}",
                    found.temperature, found.tint, found.share
                )
            },
        );
        println!(
            "{} {camera} {}: measured {t:.0} K, tint {tint:.3}; found {found}; as shot {:.2}°, \
             grey-world {:.2}°, estimator {:.2}°, neutral area {:.2}°{}",
            photo.id,
            photo.scene,
            errors.as_shot,
            errors.grey_world,
            errors.estimate,
            errors.area,
            if errors.no_area { " (none)" } else { "" },
        );
        measured.push((photo, camera, errors));
    }
    print_table(&measured);
    Ok(())
}

#[cfg(test)]
mod tests;
