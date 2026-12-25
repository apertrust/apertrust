# 0128. Crop compared against darktable's render without it

## Context

A golden case compares a port with darktable's render with the module on, its input darktable's render with the module off ([0061](0061-golden-image-tests-against-darktable-cli.md)), and the exit test adds a case's module to darktable's history ([0062](0062-the-whole-pipeline-comparison.md)). Crop keeps a window, and darktable's pipe asks every module before it for that window alone (`modify_roi_in`). darktable's output with crop on then differs from its render without crop by more than the window:

- **Demosaic asks for its output region,** no margin (`demosaic.c` 508–520), and so interpolates the window's edge without the neighbours outside it: on the golden cases every pixel over the max lies within 4 pixels of the window's edge.
- **RCD gives another result across the whole window where it starts on an odd column:** on a Nikon D5100 at the exit test's settings, a window at (1049, 284) differs from darktable's own render without crop cut there. The mean difference is 0.927 8-bit levels over 54% of its pixels. At (1050, 284) and (1050, 283) only its edge differs. With PPG they agree inside the edge. The exit test with crop added fails on the D5100 at a mean ΔE2000 of 0.278.

Apertrust renders a window of the photo as the whole photo's pixels there: its tiles, its viewport and its zoomed view all follow that rule (principle 2, [0016](0016-geometry-for-operations-that-move-pixels.md)). Its render with crop is darktable's render without crop cut to the window, a mean of 0.000 on the same comparison.

## Decision

**Crop is compared against darktable's render without it, cut by the harness to crop's window.**

- **The golden cases:** a crop case's expected output is its input, darktable's render with crop off, cut to the window: its size `modify_roi_out`'s, aligned in an export, its corner `modify_roi_in`'s, as the operation's geometry gives them. Its tolerance is none.
- **darktable's own window is checked first:** darktable's render with crop on must have the window's size. Its interior, 4 pixels in from its edge, must lie nearer the input at the window's corner than one pixel off in any direction. Otherwise the case fails before the port runs. That checks crop's geometry against darktable's, not the port against itself.
- **The exit test:** with a crop case added at full size, darktable's history leaves crop out and the harness cuts darktable's render to the window. Rotate and Perspective's case may be added beside it, a geometry before crop whose output crop cuts; no other case, since darktable's operations after crop see the uncropped image and its whole-image passes before crop the window alone. At a size, darktable crops, and the comparison stays a measurement without a bound.
- **Not a departure** in the sense of [0063](0063-departures-from-darktable-and-views-below-full-scale.md): no darktable behaviour is kept behind a harness setting. Like a smaller view, a window is the same processing over less of the photo, and darktable's dependence of demosaic on the region its pipe asks for is not reproduced. Crop's port spec records the difference and its size.

## Options considered

- **Making Apertrust's demosaic follow darktable's region:** demosaicing the window alone with darktable's edge interpolation, and RCD's result from an odd column. It would match darktable's cropped renders bit for bit. But the region would change the image, and every tile, the viewport and the zoomed view would then have to follow it. RCD's dependence on the column looks like a bug in darktable rather than a design.
- **Allowing the border:** each case's pixels over the max set to its edge's count, and the exit bar relaxed with crop. [0127](0127-a-golden-case-may-allow-a-few-pixels-over-its-max.md) rules it out: thousands of pixels allowed would hide a wrong row or column, and the odd column's difference covers the whole window.
- **Comparing the interior only:** it hides the window's edge, the place a wrong corner or size shows first, and still fails on RCD's odd column.

## Consequences

- `crop_expected` and `cut_to_window` in `crates/golden/src/ports/crop.rs` check and cut, through `ports::expected` for the golden cases; at full size the exit test leaves crop out of darktable's history (`ports::darktable_adds`) and cuts its render.
- [docs/ports/crop.md](../ports/crop.md) gives the measurements and the difference; [testing.md](../testing.md) and [crates.md](../crates.md) describe the cut.
- A later operation whose `modify_roi_in` asks for part of its input meets the same dependence of demosaic on the region. Its golden cases take darktable's input to its module, the region rendered alone ([0168](0168-a-golden-cases-input-is-what-darktables-module-reads.md)); Apertrust's pipeline renders the region from the whole photo's demosaic, as here.
