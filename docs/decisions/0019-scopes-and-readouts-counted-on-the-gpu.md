# 0019. Scopes and readouts counted on the GPU

## Context

The Scopes section shows what the viewport's frame holds (a histogram, a waveform, an RGB parade, a vectorscope, what clips), and some tool panels draw data the engine computes during rendering, the tone equalizer's mask histogram first. Whole-image results stay on the GPU ([0015](0015-whole-image-passes.md)), the engine thread never waits on the GPU ([0017](0017-threads-and-the-engines-session.md)), and tools have no engine types ([0028](0028-tools-bound-to-operations.md)). How are these counted and handed to a client?

## Decision

**Scopes: each viewport frame counted after it, outside the plan, once a client asks.**

- `Command::Scopes(Option<Graphs>)`: `None` until a client first asks, so a client without scopes pays nothing; `Some(Graphs { histogram, waveform, vectorscope })` the three totals (pixels counted, those with every channel at or below 0, crushed, those with any at or above 1) and the graphs named. Asking for what the frame shown was not counted for counts it again at once, without rendering.
- One pass of the engine's own kernel, `crates/engine/slang/scopes.slang`, over the frame in its display buffer (planned: while zoomed, the fitted pipeline's, `Frame::overview`), after colorout and before any rounding, a uniform flag per graph, so the frame is read once. Integer atomics in workgroup memory, then added to the counts buffer; the larger waveform and vectorscope straight into it.
- Bins `⌊v × 256⌋` limited to the ends, exact on every GPU. Luminance is Rec. 709's of the frame's linear light read as sRGB, encoded again with sRGB's curve, a grey its own value.
- The vectorscope is darktable's default: CIE 1976 u\*v\* against D50 through sRGB, its logarithmic scale, 128 × 128 cells, each with darktable's colour, turned as darktable shows it.
- Submitted on its own after the frame's copy, so a scopes failure never costs the frame ([0018](0018-one-submit-gate-for-the-engine-and-the-window.md)).
- **Readback:** two staging buffers in turn, each busy until its reading has been read; while both are busy the counts wait in the counts buffer, each frame's replacing the last's, so the last frame's reading always arrives. The engine thread polls between commands and never waits for a mapping.
- `Event::Scopes(Reading)`, plain data: the totals, each graph's `u32` counts, the frame's size, the GPU time and latency, and `through`, which `Frame::through` also carries, so a client pairs a reading with its frame.
- A failure turns the scopes off for the session, reported once (`SessionError::Scopes`); the frame is published all the same.

**Readouts:** what an operation measures of the photo for its tool's panel, as darktable's GUI computes from its preview pipe.

- The operation declares them: `Manifest::readouts`; `Prepared::readouts`, a `ReadoutPass` each, one pass of its kernel binding its counts buffer as `Resource::Readout`, never among `Prepared::passes`, so no export, tile, golden case or derivative sees it; `Operation::readout(id, words)`, the counts decoded on the CPU into `ReadoutValue::Histogram`.
- Planned in the viewport only, recorded after the operation's last pass; dispatched while a client asks for it by tool and its key, a whole-image result's, has changed, so a band drag counts nothing. An ask with no current count renders the pass alone, publishing no frame.
- Read back through the scopes' staging pair, one helper both use; a failure turns readouts off, never the frame (`SessionError::Readouts`).
- `Command::Readouts(Vec<ReadoutId { tool, readout }>)`, by tool, never by operation.
- `Event::Readout(ReadoutReading { tool, readout, through, value })`:
  - `None` while the tool's operation is neither planned nor hosted where it would run, for a tool over several instances while none of them is, so Levels' while it is off.
  - Counted at the input of the operation's first instance planned, for such a tool its input, whatever tab a client shows ([0140](0140-one-tool-over-several-instances-of-one-operation.md)).
- Built:
  - the tone equalizer's `mask_histogram` first: darktable's 512 bins over −10 to +6 EV, sent as its 256 over −8 to 0 EV, the pixels and the 5th and 95th percentiles;
  - AgX's `input_histogram` behind its strip ([0141](0141-agxs-page-as-redesigned-tones-and-colours.md)): each channel in its rendering space log-encoded as its curve reads it, 256 bins from Black point to White point, the pixels;
  - Curves' behind its curve, `rgbcurve`'s histograms, red, green, blue and luminance on both of the curves' axes, one reading at the tool's input, each tab drawing the set on its curve's axis, every tab on one scale ([0140](0140-one-tool-over-several-instances-of-one-operation.md));
  - Levels' behind its graph, `rgblevels`' four of its input at darktable's bins, one reading at the tool's input, each tab drawing its channel, every tab on one scale. While it runs no instance, it is counted where the operation would run, the viewport's plan hosting it on the next operation run ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)).

## Options considered

- A whole-image pass in the plan for the scopes: its result would still need this readback.
- Counting in colorout's kernel: ties every operation that ends the pipe to the scopes.
- The totals counted for every client: paid every frame with nothing to show.
- Bins on the 8-bit codes, `round(v × 255)`: edges depend on each GPU's rounding.
- One staging buffer, or waiting for the mapping: drops readings during a drag, or blocks the engine thread.
- A readout as an image the engine counts: 15 MB more at 2400×1600 and a write on every render; the mask read back and binned on the CPU; planning the pass only while asked, a rebuild per ask.

## Consequences

- On the M4 at 2400×1600 the count takes 0.64 to 0.67 ms of GPU time with the totals or histogram, 1.25 ms with the waveform.
- With a tool's view on: the scopes count the edit's own frame, rendered beside the view's while they read one, never the view's ([0107](0107-packed-lines-one-line-row-with-end-items.md), built).
- With the zoomed view: the scopes count the fitted viewport pipeline's frame while zoomed, and readouts are measured at their operations in that pipeline (planned), so both are the same at every zoom ([0099](0099-the-zoomed-view-a-detail-pipeline-beside-the-fitted-one.md)).
- A readout that takes places is measured at a reading Adjust photo mode's places, the pointer's and one fixed. The engine writes the places' boxes in the operation's input, in the readout's key. A moved place is a sample-only render from the edit cache, decoded into each place's mean and sent in the `PhotoMode` fact. The tone equalizer's `mask_at` is first ([0139](0139-a-reading-adjust-photo-mode-the-tone-equalizers-adjust-on-the-photo.md)). An Auto is a `Command::Compute` the session works out from the current reading through the tool's `ProcessingTool::apply`, refused while none is current; the tone equalizer's Fit zones first ([0137](0137-the-tone-equalizers-page-as-redesigned-tones-and-zones.md)). A reading over an area is a picker's, the engine's own reduction rather than an operation's readout, read back through the same staging pair ([0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md)), which also restricts the scopes' count to the Colour picker's selection on request.
- A reading never feeds processing here. The one read that does, once per photo, is the raw's histogram an operation reads in `prepare` ([0087](0087-the-raws-histogram-counted-once-for-an-operation-that-reads-it.md)).
