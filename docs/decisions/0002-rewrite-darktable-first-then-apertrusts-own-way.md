# 0002. Rewrite darktable first, then Apertrust's own way

## Context

A major part of Apertrust is built on darktable's trusted colour science. How close should the first tools stay to darktable? When does that closeness end? What is Apertrust's relation to darktable afterwards?

Mirroring darktable needs no product choice per control, since every darktable widget is already a view of one stored parameter, and it proves the engine and the edit on tools photographers know.

## Decision

**The first pass rewrites darktable's modules as darktable has them,** in Apertrust's interface: one tool per darktable module Apertrust includes, under darktable's name, its parameters as the controls under darktable's labels and ranges ([0029](0029-a-tool-is-darktables-page.md), [0030](0030-controls-as-darktables.md)).

**The mirroring rule:**

- darktable's names, in British spelling.
- A tool's, control's and option's id is its English label in snake_case, the operation and its parameters keeping darktable's names ([0136](0136-ids-follow-the-interfaces-english-words.md)): `white_balance` over `temperature`, `tone_equalizer` over `toneequal`.
- The raw tools are darktable's three, Raw Black/White Point, Highlight Reconstruction and Demosaic, not one combined tool.
- Both of darktable's white balances, their processing darktable's, White Balance's page Apertrust's own ([0027](0027-both-of-darktables-white-balances.md), [0131](0131-tones-a-tool-of-apertrusts-own.md)).
- Tools that do another's job are left out: colour zones (the colour equalizer's), monochrome (colour calibration's grey), base curve and the other display-referred legacy tone tools, and every module darktable marks deprecated.
- darktable's processing as darktable has it:
  - its v5.0 pipeline order ([0022](0022-pipeline-order-and-the-default-pipeline.md));
  - its parameters and defaults (colour balance rgb's `contrast` as darktable's percentage and `grey_fulcrum` at 18.45 %, darktable UCS its default saturation formula);
  - the tone equalizer's own curve;
  - Curves drawn as darktable's rgb curve graph.
- Whatever follows from the rule is decided by the rule. Only a deviation, scope darktable does not cover (layers and masks, the library, export, AI) and blockers need the maintainer's decision.

**The agreed differences**, kept because they make the later evolution easier:

- one view and Apertrust's design system;
- layers in place of darktable's instances and per-module masks ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md));
- darktable's order kept fixed;
- the tone mappers as one tool, Dynamic Range, its method chosen per edit ([0033](0033-one-tone-mapper-per-edit.md), [0142](0142-dynamic-range-one-tool-with-a-method-row.md));
- darktable's legacy and overlapping modules left out.

**Tools of Apertrust's own design join the first pass,** each decided on its own, of two kinds ([0131](0131-tones-a-tool-of-apertrusts-own.md)):

- **A darktable tool with a page of Apertrust's own,** its controls, stored values and processing still darktable's, so it is compared with darktable and counts toward the migration's end as its module: Exposure's page, as the wireframe's board designs it ([0088](0088-exposures-page-as-redesigned.md)), and White Balance's ([0027](0027-both-of-darktables-white-balances.md)).
- **A tool over an operation of Apertrust's own,** off on a new photo, tested without darktable and counting neither way toward the migration's end: Tones, four sliders.

An unedited photo still renders as darktable's. Every other tool keeps darktable's page.

**The migration ends once, for the whole project,** at the end of Phase 3, when:

- every darktable module of the first pass is in the app, as its operation and its tool, and passes its comparisons. A tool over an operation of Apertrust's own counts neither way (darktable's retouch is not one: it is ported as retouch layers in Phase 4, [0034](0034-layers-masked-tool-instances-in-a-fixed-order.md)), and
- darktable's edits that use only ported modules import and render as in darktable ([0051](0051-importing-darktables-edits.md)).

**Until then** image quality is judged against darktable-cli at the reference release ([0003](0003-the-reference-is-darktables-latest-stable-release.md)): golden ΔE2000 comparisons with per-case tolerances ([0061](0061-golden-image-tests-against-darktable-cli.md)) and the whole-pipeline comparison ([0062](0062-the-whole-pipeline-comparison.md)).

**After it** Apertrust evolves on its own:

- Its own renders, taken at the commit that completes the migration, are the baselines. A change to a baseline is a deliberate, reviewed decision with its size stated, never a re-render to make a check pass.
- The slider tables held to darktable's (`DarktableSlider`, `testing::slider_differences`) become Apertrust's own recorded slider baselines (`SliderSpec`): a slider change is then a reviewed baseline change, as a render's is.
- It claims no dependency on darktable: neither the harness's gates nor the docs present darktable as the reference.
- The rule for departures during the migration ([0063](0063-departures-from-darktable-and-views-below-full-scale.md)) ends: a processing change is a baseline change.
- **One narrow exception:** darktable-cli stays the reference for decoders of images other than raws, what a file holds, compared on the decoded samples before any processing, never for the processing ([0111](0111-images-other-than-raws-opened-and-edited-as-darktable-does.md)). A decoder added after the migration is checked against darktable-cli's decode, its profile and render against Apertrust's own baselines, first rendered at the commit that adds it.

**At every stage:** nothing of darktable is ever loaded or linked; edits made with the migrated tools keep looking exactly as they did; files ported from darktable keep darktable's copyright and provenance, as the GPL requires ([0064](0064-licences-gplv3-darktables-provenance-and-bundled-fonts.md)).

## Options considered

- Simplified tools of Apertrust's own design before the rewrite works: one product choice per control that sets several parameters, before the engine and the edit are proven.
- Mirroring every darktable module, legacy and overlapping ones included: copies the confusion the agreed differences remove.
- darktable's modules without a tool layer, operations and their parameters in the edit: makes any later change of tools a migration of the edit format.
- A per-tool end of the migration: tools share colour maths and a pipeline, so one tool evolving while its neighbours are compared would make the whole-pipeline comparison meaningless.
- darktable as the permanent reference: ties every later improvement to darktable's behaviour.
- Ending the comparisons at once: the migration is what earns the trust; without darktable's renders a port's error has nothing to show it.

## Consequences

- Tools stay a layer over operations, and edits store tool values with versions ([0028](0028-tools-bound-to-operations.md)), so later tools can rebind to the same operations and old edits migrate without touching a kernel.
- [tools/README.md](../tools/README.md) holds the first pass's tools and rules; each port follows darktable's source at the reference release, and each tool of Apertrust's own design its decision and its page.
- Before the end of Phase 3: where Apertrust's own baselines are kept (per GPU), and what the cases' inputs become.
