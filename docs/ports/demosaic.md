# Port spec: demosaic

Source: darktable (the reference release, commit 20891f6c6f), `src/iop/demosaic.c` (`reload_defaults()`, `commit_params()`, `process()`), with `src/iop/demosaicing/ppg.c` (`demosaic_ppg`), `rcd.c` (`rcd_demosaic`), `xtrans.c` (`xtrans_markesteijn_interpolate`) and `vng.c` (`_vng_lininterpolate`). OpenCL: `data/kernels/demosaic_rcd.cl` and `demosaic_markesteijn.cl`, whose per-pixel form the kernel follows. The reference is darktable's CPU path. Markesteijn's homogeneity threshold and the third of its 2×2 blocks of green follow darktable 5.8.0 instead (`release-5.8.0`, commits c57e176834 and 152028f1f7), ahead of the reference release (decision 3).

Status: ported.

- **Code:** the kernel is `slang/demosaic.slang` in `crates/op/demosaic`, with its operation and setup in `src/lib.rs`.
- **Coverage:** only RCD and Markesteijn 1-pass, darktable's defaults for Bayer and X-Trans sensors. RCD runs inside the band of PPG that darktable keeps at the edges. Markesteijn 1-pass runs inside darktable's band of linear VNG. The other methods return `NotPorted` (decision 51). Among them are VNG4 and Monochrome, darktable's defaults for a pattern of four colours and for a raw with no colour filters, which are refused. Green equilibration, colour smoothing, dual demosaicing and capture sharpening also return `NotPorted`.
- **Checks:** with the same parameters the raw stage matches darktable to a mean difference of about 1e-8 (Results). Checked on one GPU so far.
- **Tool:** Demosaic (`docs/tools/demosaic.md`), darktable's page, in the Complete workspace's Raw tab (decision 38), its defaults the operation's, the methods and controls not ported drawn disabled.

## Purpose

The last operation of the raw stage: each photosite measured one colour, and demosaic estimates the other two from its neighbours, turning the mosaic into an RGB image in the camera's colour space. RCD (ratio corrected demosaicing, Luis Sanz Rodríguez) interpolates green along the more uniform of the vertical and horizontal directions, using colour ratios, then red and blue along the more uniform diagonal. Markesteijn's X-Trans algorithm interpolates in four directions and keeps, per pixel, the most homogeneous ones in YPbPr. Its tool is Demosaic, darktable's, in the Raw tab (`docs/tools/demosaic.md`).

## Pipeline

- **darktable position:** after temperature and highlight reconstruction (order 8.0), before colorin.
- **Domain:** scene-referred; raw in, camera RGB out.
- **Input and output:** the white-balanced mosaic, `f32`, the active area, in (`Format::Mosaic`); RGB, the manufacturer's declared crop, out (`Format::Rgba`, alpha 0 as darktable writes it). The passes run over the whole mosaic and only the passes that write the output crop it, so demosaic has real neighbours at the edges of the declared image (decision 23).
- **Assumes earlier modules:** rawprepare and temperature: RCD reads the processed maximum temperature leaves (decision 21).
- **Layer support:** background only.

## Parameters

darktable params version 6: `green_eq` (enum), `median_thrs` (f32), `color_smoothing` (enum), `demosaicing_method` (enum), `lmmse_refine` (enum), `dual_thrs`, `cs_radius`, `cs_thrs`, `cs_boost` (f32), `cs_iter` (int), `cs_center` (f32), `cs_enabled` (gboolean).

| Name | darktable field | Type | Range | Default | Owner | Meaning |
| --- | --- | --- | --- | --- | --- | --- |
| Method | `demosaicing_method` | choice, darktable's 17 methods | | darktable's `reload_defaults`: `rcd` for Bayer, `markesteijn` for X-Trans, `vng4` for a pattern of four colours, whatever its size, and `monochrome` for a raw with no colour filters, as darktable's monochrome sraw (Open questions) | Demosaic | The algorithm; only RCD and Markesteijn 1-pass are ported, and the tool lists the sensor's methods (decision 30) |
| Match greens | `green_eq` | choice: `no`, `local`, `full`, `both` | | `no` | Demosaic | Green equilibration; not ported |
| Edge threshold | `median_thrs` | f32 | 0 to 1 | 0 | Demosaic, not ported: PPG only | PPG's pre-median |
| Colour smoothing | `color_smoothing` | choice: `off` to `five` | | `off` | Demosaic | Median passes on colour differences; not ported |
| LMMSE refine | `lmmse_refine` | choice | | `median` | Demosaic, not ported: LMMSE only | |
| Dual threshold | `dual_thrs` | f32 | 0 to 1 | 0.2 | Demosaic, not ported: dual methods only | |
| Capture sharpening | `cs_enabled`, `cs_radius`, `cs_thrs`, `cs_boost`, `cs_iter`, `cs_center` | bool, f32, int | darktable's | off | Demosaic, not ported | Not ported |

`commit_params` falls back to the sensor's default when the method is for the other kind of sensor (an X-Trans method on Bayer gives RCD, and the reverse Markesteijn); `prepare` does the same.

## Parameter versions

Version 2 (`green_eq`, `median_thrs`), 3 (adds smoothing, method, LMMSE refine), 4 (dual threshold 0.2), 5 (capture sharpening's parameters), 6 (`cs_enabled`). Apertrust's schema is version 1 and holds version 6's fields; golden sidecars carry version 5.

## Setup on the CPU

`prepare` builds the passes and their planes. RCD reads its input over the processed maximum (`dt_iop_get_processed_maximum`: the largest channel's, at least 1) and scales back. Markesteijn's set-up is darktable's: a hexagon of eight offsets around each position of the 3×3 repeat (`allhex`) and the solitary green's position, computed from the pattern as it sits at the mosaic's corner on the sensor (decision 21).

## Per pixel

**Bayer, `rcd_demosaic`:** `demosaic_ppg` runs over the whole mosaic first. On the outermost three photosites it takes each colour's mean in the 3×3 neighbourhood. Elsewhere it takes green by PPG's gradients, then red and blue from the green. RCD's steps 0 to 4.3 follow: populate, vertical and horizontal discrimination, low-pass filter, green at red and blue, diagonal filters and discrimination, red and blue. Green at red and blue is darktable 5.8.0's, ahead of the reference release (decisions 3 and 166; tag `release-5.8.0`, commit f98f01ab71, `rcd.c` lines 109 and 249, from darktable's commit 72caeec823): each cardinal estimate's numerator gains `_cardinal_eps` of the strongest of the four gradients, `eps` up to a gradient of `eps` + 1e-4, 0 from `eps` + 1e-3, a smoothstep between. Without it green comes out a little low in flat areas, which adds chroma noise and maze; at edges the term would overshoot, so it fades out there. RCD's result replaces PPG's 9 or more photosites from the edges (`RCD_MARGIN`). darktable runs RCD only when the mosaic is at least 20 photosites in both directions.

The kernel follows the CPU loops' bounds exactly, and their planes:

- The half-width `lpf` and `PQ_Dir` share one plane, so step 4.2 reads low-pass values where step 4.1 wrote no direction.
- The diagonal filters are stored for odd columns only, so step 4.1 reads them at asymmetric neighbours.
- Both packings use an even row stride, as darktable's tiles of 112 have.
 The vertical and horizontal discrimination is 0 within 4 photosites of the edges, as in darktable's zeroed tile planes.

**X-Trans, `xtrans_markesteijn_interpolate` with one pass:** the steps, in order, are:

- the green bounds of each red and blue pair;
- green in four directions;
- red and blue at solitary greens (six steps, alternately horizontal and vertical, the better of the two by steepness for the last two directions);
- red at blue and blue at red;
- red and blue for the 2×2 blocks of green (the first two directions only, as darktable fills them), multiplied by a third as 5.8.0 does, not divided by 3;
- YPbPr (ITU-R BT.2020);
- second derivatives along each direction;
- homogeneity counts against 8 times the smallest derivative, at least 1e-10 as in 5.8.0, then their 5×5 sums;
- the mean of the directions within an eighth of the most homogeneous.
 `_vng_lininterpolate` then replaces everything within 12 photosites of the edges. On the outermost photosites it takes each colour's mean in the 3×3 neighbourhood. Inside them it takes a weighted mean of each colour's neighbours (2 along the axes, 1 on the diagonals).

The CPU's tiles pad the mosaic with mirrored photosites; nothing that reaches the result 12 or more photosites from the edges depends on them, so the kernel computes over the mosaic alone.

## Neighbourhood and scale

- **Neighbourhood radius:** 10 for RCD, 12 for Markesteijn 1-pass (darktable's tiling borders); the manifest gives 12.
- **Scale dependence:** none: demosaic runs at full resolution, and the viewport downscales after it (decision 12).
- **Region-of-interest changes:** the output is the declared crop of the input; the passes run over the whole input (`Pass::size`, decision 21).

## Precision and special values

- darktable's maths is `f32`; RCD's divisions are guarded by `eps` (1e-5) and `epssq` (1e-10), as here. Input is clamped at 0 before RCD and Markesteijn, and the output never negative.
- Direction choices compare floats (`|0.5 − VH| < |0.5 − neighbourhood|`, homogeneity thresholds), so a rounding difference occasionally tips one, changing a small cluster of pixels by up to a few hundredths: the source of the rare differences below.

## CPU and OpenCL differences in darktable

darktable's OpenCL RCD computes the discrimination planes over a wider area than the CPU, and its Markesteijn green bounds take both photosites of a pair's hexagons where the CPU's walk takes the first one's. The kernel follows the CPU in both; the corpus confirms it (Results).

## Deliberate differences

- **Only RCD and Markesteijn 1-pass are ported** (decision 51): PPG alone, AMaZE, VNG4, LMMSE, VNG, Markesteijn 3-pass, frequency domain chroma, the passthroughs, Monochrome and the dual methods return `NotPorted`, as do green equilibration, colour smoothing and capture sharpening. Mosaics under 16 photosites, for which darktable switches to VNG, do too.
- **RCD's green at red and blue photosites is 5.8.0's,** ahead of the reference release (Per pixel): its cardinal estimates carry `_cardinal_eps`. This changes green, and red and blue after it, by about 1e-6 of the processed maximum in flat areas, well inside `raw-run`'s bound against the reference release. 5.8.0's other changes to RCD are not followed. They change rounding only: `mixf`, an fma, for `interpolatef`, and `demosaic.c` built with `-ffp-contract=off` where 5.6.2's `rcd.c` contracted. The OpenCL kernel's fixes (odd widths, its edge rows, precise divisions) concern only its own differences from the CPU path.
- **A pattern of four colours and a raw with no pattern are refused** (`prepare`: colour filters other than red, green and blue; monochrome raws), so their darktable defaults, VNG4 and Monochrome, which the operation's defaults follow, never render.
- **The declared crop** (decision 23): darktable writes the whole active area, with PPG or VNG at its edges; Apertrust writes the manufacturer's size, so on most cameras the edge bands are cropped away.
- **Contrast sensitivity's default** is the params' 0.4. darktable's `reload_defaults` computes `cs_thrs` from the photo (`_get_variance_threshold`, `src/iop/demosaicing/capture.c`, line 49). It is 0.07 lower for a raw white point above 4096, then 0.012 lower for each 100 ISO below 600 and higher above, the ISO within 100 to 1000. Capture sharpening is not ported, so it never renders.
- **Two of darktable 5.8.0's Markesteijn fixes, ahead of the reference release:** the homogeneity threshold is `max(8 × smallest, 1e-10)`, so a flat region of zero derivatives, black or clipped, is not decided by exact equality, and the 2×2 blocks of green multiply by a third, as a division rounds differently (WGSL's to 2.5 ULP) and tips the choices after it. 5.8.0's other Markesteijn changes are in code not ported: the same third in the 3-pass green recalculation and in frequency domain chroma, and the OpenCL kernels.
- **Memory:** RCD's planes take about 26 bytes per photosite and Markesteijn's 96 (darktable's CPU path works in tiles); the engine's tiling bounds them.

## Tool binding notes

The Demosaic tool is darktable's (decision 2; `docs/tools/demosaic.md`). It sits in the Complete workspace's Raw tab, after Highlight reconstruction (decision 38), in the raw stage where darktable has it (`docs/tools/README.md`). It shows:

- the method, the per-method thresholds, LMMSE refine, colour smoothing, match greens and the Capture sharpen toggle, each shown where darktable's `gui_changed` shows it;
- capture sharpening's five controls, darktable's collapsible section, as a collapsible group shown while the toggle is on (decision 29).

It owns every parameter. Its defaults are the operation's for the photo, so an untouched tool sets nothing. What is not ported is drawn disabled and refused. A change re-runs demosaic (decision 12).

## Actions

darktable's actions for the module (decision 98), with their Apertrust ids. Built: the tool's own actions, its cursors and `tool-<tool>-enable`; the control, row, group, tab, picker, view and setting actions, and the tool node's elements, come with decision 98's generated actions (planned):

| darktable | Its default | Apertrust |
| --- | --- | --- |
| `method`, a dropdown, one for each kind of sensor | none | `tool-demosaic-control-method`, one dropdown whose list follows the photo's sensor |
| `dual threshold`, `edge threshold`, `iterations`, `radius`, `contrast sensitivity`, `corner boost`, `sharp center`, the sliders | none | `tool-demosaic-control-dual_threshold`, `-edge_threshold`, `-iterations`, `-radius`, `-contrast_sensitivity`, `-corner_boost`, `-sharp_centre` |
| `LMMSE refine`, `color smoothing`, `match greens`, the dropdowns | none | `tool-demosaic-control-lmmse_refine`, `-colour_smoothing`, `-match_greens` |
| `capture sharpen`, a toggle | none | `tool-demosaic-control-capture_sharpen` |
| `capture sharpen controls`, the collapsible section | none | its group's action |
| the quads of `dual threshold`, `contrast sensitivity` and `corner boost`, mask views, and of `radius`, which calculates it | none | not ported (`docs/tools/demosaic.md`, Gaps) |

The module's own `show`, `reset` and `presets` elements are the node `tool-demosaic`'s, and `enable` has no counterpart: the tool is always on, as darktable gives the module no button for it (decision 98); `focus` is not ported.

## Gradients

None: the raw stage exports no derivatives (decision 21).

## Test plan

- **`apertrust-golden raw-run`:** rawprepare, temperature and demosaic with their defaults on the GPU, against darktable's render with the same parameters and its own demosaic, compared over the declared crop. It renders darktable's side with the reference release (`--reference` takes `release`, `master` or `next`, decision 166). Passes when under 0.05% of pixels differ by more than 1e-4 and the mean difference is under 1e-6. Rounding tips the occasional direction choice, most often Markesteijn's homogeneity ties across flat, clipped highlights (the X100VI's differing pixels have a median green of 0.995, at the white point). A porting error shows as a mean above 1e-6 and whole percents of pixels, as the lossy ARWs' different input does.
- **`raw-run --reference next`:** the same chain against darktable 5.8.0, highlight reconstruction off on both sides (decision 166), which checks RCD's green estimate as 5.8.0 has it. Run it on every Bayer raw beside the reference release's.
- **Engine tests:** a grey scene, white balanced, demosaics to grey everywhere, edge bands and interior, Bayer and X-Trans, at the declared crop.
- **Unit tests:** the default method by sensor, the passes and planes, the pattern's colours from the mosaic's place on the sensor, the X-Trans hexagons and solitary green, what is not ported.

## Results

Apple M4, darktable's five test raws and the 40 raw.pixls.us samples: rawprepare, temperature and demosaic with their defaults against darktable with the same parameters, over the declared crop (`raw-run`).

| Sensor | Raws | Mean \|Δ\| | Pixels over 1e-4 | Largest \|Δ\| |
| --- | --- | --- | --- | --- |
| Bayer, RCD | 25 | 8e-9 to 8e-7 | 0.0000% to 0.0042% | 1.2e-3 to 6e-1 (Pixel 4a) |
| X-Trans, Markesteijn | 5 | 2e-8 to 3e-7 | 0.0030% to 0.0194% (X-T5), 0.0130% (X100VI) | 5e-3 to 3e-2 |

With 5.8.0's threshold and third, on an AMD Radeon 780M (RADV), the five X-Trans raws differ from the reference release in 0.0069% to 0.0294% of pixels (X-T5), a mean of 6e-8 to 2e-7, and from 5.8.0's official package in 0.0034% to 0.0158%, a mean of 3e-8 to 1e-7, in a one-off `raw-run` with 5.8.0 as darktable's side, highlight reconstruction off on both sides (Open questions); the whole pipeline of the three corpus X-Trans raws stays within the exit test's bound against the reference release (0.0003% to 0.0005% of pixels over ΔE 2.3).

Every edge band matches exactly: PPG's 9 photosites around RCD and the 12 of linear VNG around Markesteijn. The differences are isolated clusters in the interior where a direction choice tips. The three Sony lossy ARWs differ from the start (decision 23), by 4e-5 to 1.4e-4 on average after demosaic; they are not counted above.

**RCD's green estimate from 5.8.0,** on the AMD Radeon 780M (RADV): `raw-run` on the 24 Bayer raws that pass, against 5.6.2 and against 5.8.0. Against 5.8.0 the means that 5.6.2's estimate raised fall back: the EOS R5's from 6.1e-8 to 1.0e-8, the EOS R6 Mark II's from 6.1e-8 to 1.6e-8 and the K-3 Mark III's from 2.0e-7 to 5.2e-8. Against 5.6.2 they rise by as much and stay within the bound. The other raws move by 3e-9 at most. Every Bayer pipeline case that passed still passes against 5.6.2; Sony's two lossy ARWs still fail it, waiting for rawler's dither-seed fix. Four fail against both releases, the same before and after the change: the 40D, on its camera matrix, and the three Sony lossy ARWs. The Pixel 4a fails against 5.8.0, mean 2.7e-6 and 0.014% of pixels, unchanged by this change. It fails as much against 5.6.2 with highlight reconstruction off on both sides (mean 4.6e-6, 0.025%), so the gap comes with highlight reconstruction off, not with 5.8.0.

## Open questions

- A raw with no colour filters: the image context gives `cfa: None` to every raw that is not a mosaic. That covers two kinds. One is a linear raw (the corpus's lossy Adobe DNG, iPhone 12 Pro DNG, Canon sRAW and Sony small lossless ARW). The other is a raw of a monochrome sensor (the Leica M Monochrom). darktable reads the first as a colour sraw: demosaic is not applicable and `reload_defaults` gives RCD. It reads only the second, of one component a pixel, as its monochrome sraw, with Monochrome. The context cannot tell them apart yet, so the defaults take the monochrome sraw's. Settle it when the pipeline first takes either. Highlight reconstruction's spec notes the same gap.
- `raw-run` against 5.8.0: the harness has no such reference for the raw stage, so the two 5.8.0 fixes are checked against it only by a one-off run until the project moves to 5.8.0 or `raw-run` takes `--reference next`.
- Memory: RCD's and Markesteijn's planes at 50 to 100 megapixels, where the engine's tiling has to bound them.
