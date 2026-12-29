# 0174. A tool's default on state per photo: Highlight Reconstruction off where nothing is clipped

## Context

darktable 5.8 turns inpaint opposed off on a raw with a clean history when its first full-pipe render finds no clipped photosite (`a42d70c8bc`, darktable's pull request 22472). It does so with a history item. The pixels are the same either way: inpaint opposed changes only a photosite at or above its colour's clipping level, so on a raw with none it copies its input ([../ports/highlights.md](../ports/highlights.md), Per photosite). Of the 40 raw.pixls.us samples the port measures, 15 have no clipped photosite.

Apertrust leaves Highlight Reconstruction on, as darktable 5.6 does. A tool's kind, always on, on by default or switched, is per tool and per kind of photo ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md), [0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)): `ProcessingDefinition::on_by_default()` answers from the definition alone. A tool's default values already come from the photo ([0173](0173-a-tools-defaults-for-a-photo-read-its-operations-defaults.md)). Its default on state does not.

Following darktable's way would add a history step the person never took, and its state would flip after the photo opens, on a result the GPU computes. A tool that is off must leave the photo untouched ([0032](0032-tools-off-until-first-touched.md)), and every computer must give the same image.

## Decision

**A tool on by default may be off by default on a given photo, decided when the photo opens.** A raw with no clipped photosite opens with Highlight Reconstruction off, as its default. That is no history step and no edit entry. Apertrust does not follow darktable 5.8's switch-off with a history item. Planned, not built, and not in 0.1: darktable 5.8's change moves no pixel, so the move to 5.8 does not wait for it.

### The flag: whether the raw has a clipped photosite

- **Its input is fixed.** The flag comes from the raw and its as-shot data alone, never from the edit. Each photosite is prepared with the raw's own black and white levels (Raw Black/White Point's defaults) and multiplied by its colour's as-shot white balance coefficient. It is clipped when it is at or above inpaint opposed's level at the photo's default clipping threshold: `0.987 × clip × coefficient`, `clip` the lower of 1 and the photo's linear response limit ([../ports/highlights.md](../ports/highlights.md), Setup). The pass restates that arithmetic in fp32 as rawprepare, temperature and inpaint opposed do it, over every photosite highlight reconstruction reads, and counts a photosite clipped already at a relative 2^-20 below the level, more than the fp32 rounding of the multiplies.
- **White Balance never changes it.** The mosaic highlight reconstruction reads is white-balanced by the same coefficient its level is scaled by, so the coefficient cancels, and the margin covers the rounding: whatever white balance the edit holds, no photosite reaches the level where the flag says none does.
- **It is in the image context:** `ImageContext::clipped`, `Option<bool>`, `None` until it is known and on any photo the scan does not cover: an image that is not a raw, and the sensors inpaint opposed is not ported for (linear, four-colour and monochrome raws).
- **A short GPU pass** of the engine's own, outside any plan, over the full-resolution mosaic as uploaded, never a downscaled view ([0007](0007-a-software-gpu-instead-of-a-cpu-path.md), [0016](0016-geometry-for-operations-that-move-pixels.md)). It reduces to one word, clipped or not, as the raw's histogram is counted ([0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)). A mosaic larger than one binding is read in row windows ([0014](0014-row-strips-for-images-over-one-binding.md)).
- **In the first render's submission.** The pass is encoded with the photo's first render and its word read back with that frame's results, mapped and never waited for, so the first frame never waits for it.
- **Until it is known, the tool counts as on,** darktable's default. Where the default then turns it off, nothing reaches its level, so the first frame equals the frames after it.
- **Cached on disk with the photo's data,** keyed by the raw's fingerprint ([0053](0053-finding-folders-and-photos.md)) in a limited kind of the cache, Raw facts (`raw-facts/`), one small entry per raw, its version the decoder's and the pass's own ([../cache.md](../cache.md)). A later opening reads it before the values report and costs nothing on the GPU. Losing the entry costs one pass.
- **Every client gets the same flag:** the viewport, an export, a thumbnail, the CLI and MCP, of an unopened, unedited photo included, from the cache where the client has one, or from one pass. A client that writes the photo's sidecar or reports the tool's state from a raw whose flag is not cached waits for the pass: the CLI's `edit`, and MCP's values. A render needs no wait, since the tool on gives the same pixels.
- **A failure** leaves the flag `None` and the tool on, its kind's default and the safe one, and the next opening tries again. It is reported in the log alone, since the tool on renders what it would off wherever the flag would have turned it off.

### A per-photo default on state in the tool layer

- **`ProcessingTool::off_by_default(&self, image: &ImageContext) -> Option<OffByDefault>`,** provided as `None`, says for a tool on by default whether it is off on this photo, and why: a reason with its message id. The session asks it with the photo's image context, as it asks the tool's defaults ([0173](0173-a-tools-defaults-for-a-photo-read-its-operations-defaults.md)), and carries the answer wherever the kind's `on_by_default()` answers now: `ToolValues::is_on` and `set_on`, `edit::instances`, the sidecar and the history. `check::accept` refuses it on a switched or always-on tool.
- **Highlight Reconstruction is its first user:** off by default where `image.clipped` is `Some(false)`, its reason `nothing_clipped`.
- **Only while Raw Black/White Point is untouched.** The flag holds at the raw's own levels, and an edit to Raw Black/White Point, a lower white point or other black levels, can bring photosites to the level that the pass did not count. So the session hands Highlight Reconstruction a context whose `clipped` is `None` while any of Raw Black/White Point's controls is off its photo's default, as it hands Crop alone the context's `stage`. The tool is then on by its kind, with no reason, and back off by default once those levels return to the photo's. This is the one fact of another tool a default reads: whether it is untouched, never its values. It moves the default only towards on, the state that renders every photosite as darktable does.
- **Off by its photo's default** behaves as the tool on by default turned off ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)): its operations are left out of the plan, and the tool is untouched (0032).
- **Only the person turns it on:** its rocker or `Enable`, or a write of one of its controls, which turns any tool on by default that is off back on (0115). A lowered threshold through that control, so, turns it on. Nothing else does, but Raw Black/White Point moved off its defaults, which takes the default back to on (above). White Balance cannot make a photosite clip, since its coefficient scales the level too.
- **Its reset** returns it to its photo's default: `ResetTool` clears its values and leaves it off on a raw with nothing clipped, and on elsewhere; `Reset` does the same.
- **The edit and the sidecar** hold an on state only where it differs from the photo's default. A tool on by default writes `apertrust:enabled="false"` while off on a photo whose default is on, as now, and `"true"` while on where its photo's default is off. A file without it reads as the photo's default ([0048](0048-the-apxmp-format.md)).
- **The history** keeps its default steps as they are ([../history.md](../history.md), Original and the default steps). Highlight Reconstruction's default step is the tool at its photo's default, off on a raw with nothing clipped, so the list of steps and their numbers never depend on the pass.
- **The values report** says the tool is off by its photo's default and why: `ToolState::off_by_default`, the reason's message id. `ToolState::enabled` is false and `ToolState::off` false, since the edit does not hold it off.
- **The app** draws the rocker Off, as for any tool off, and the header's tooltip gives the reason: "Nothing in this photo is clipped.", in the four languages.

### Cost

The pass reads the mosaic once per photo: a few milliseconds at 61 MP, to be measured on the Apple M4, the RTX 5060, the Radeon 780M and a software GPU when it is built. A cached flag costs nothing. On every raw with nothing clipped, Highlight Reconstruction's five passes, 18 to 19 ms of GPU time at 61 MP on the M4 ([../ports/highlights.md](../ports/highlights.md), Timing), leave the plan of every render that runs the raw stage from then on: opening, every export and thumbnail, the zoomed view, and every White Balance and raw-stage drag.

## Options considered

- **Follow darktable 5.8: switch the tool off with a history item** after the first full-pipe render finds nothing clipped. Rejected: a history step the person never took, and a state that flips after the photo opens, depending on a GPU result.
- **Keep the tool on, and only say that nothing is clipped,** a readout or a tooltip. Rejected: the work is still done on every render, and the tool's state still says it works.
- **Keep today's behaviour as a deliberate difference.** Rejected: the per-photo default gives darktable's result without its costs.
- **The flag from the edit as it stands,** its white balance, levels and threshold. Rejected: the default would change as the person edits other tools, and a tool's default must not depend on another tool's values.
- **A pass again at the edit's levels** whenever Raw Black/White Point changes, the flag keyed by those levels. Rejected: a count and a readback on every step of a levels drag, the frame before it with the tool in the wrong state or waiting for it, a cache entry per set of levels, and a default that turns off and on as the white point moves. Reading only whether Raw Black/White Point is untouched costs nothing and errs towards on.
- **The default off whatever Raw Black/White Point holds.** Rejected: a lowered white point would clip photosites with the tool off, showing the magenta highlights the tool exists to prevent.
- **The flag from a downscaled view or the embedded picture.** Rejected: a downscale averages a lone clipped photosite away, and the answer must be the one the full-resolution mosaic gives on every computer.

## Consequences

- **The engine:** the scan's kernel and its place in the first render's submission, `ImageContext::clipped`, the readback with the frame's results, and the Raw facts cache kind, read and written by the session ([../engine.md](../engine.md#clipped-photosites), [../cache.md](../cache.md#kinds)).
- **The tools:** `ProcessingTool::off_by_default` and `OffByDefault`, carried into `ToolValues`, `edit::instances`, the sidecar and the history; `ToolState::off_by_default`; Highlight Reconstruction's answer and its reason in the four locales ([../tools/README.md](../tools/README.md), rule 4).
- **Tests:**
  - the pass's word agrees with a count of rawprepare's and temperature's output at the photo's defaults on every corpus raw, the 15 samples with nothing clipped among them;
  - on each raw with nothing clipped, the tool off by its default renders byte for byte as the tool on at its defaults, through the export and the viewport;
  - a change of White Balance leaves the flag and the default as they were, and so does the clipping threshold but that its write turns the tool on;
  - a control of Raw Black/White Point off its default takes the default to on, with no reason, and its reset takes it back to off;
  - the tool off by default is untouched (0032), its reset leaves it off, and a write of its control turns it on;
  - the sidecar's `enabled` round trip on a photo of each default.
- **The docs:** [../ports/highlights.md](../ports/highlights.md) records darktable 5.8's switch-off and this answer; [../tools/highlight-reconstruction.md](../tools/highlight-reconstruction.md) lists it as planned; [../roadmap.md](../roadmap.md) holds it after 0.1.
- **Importing darktable's edits** ([0051](0051-importing-darktables-edits.md), planned): a darktable 5.8 history whose highlights item switches the module off on a raw with nothing clipped imports as the tool off, which is that photo's default.
