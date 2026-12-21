# 0051. Importing darktable's edits, module by module

## Context

Many of Apertrust's first users come from darktable with years of edited photos. The first pass rewrites darktable's modules as darktable has them ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), and each port already decodes darktable's parameters for its golden cases, so darktable's history can be read into the same tools. Many edits use only the modules already ported, so they can import long before the migration ends.

Most others use one or two modules Apertrust cannot yet take: one not ported, a second instance, a mask. Refusing such an edit whole would throw away everything else in it. Importing the rest renders a photo that differs from the one the person edited in what was left out, so the cost is told: the import says, module by module, what it left out and why.

## Decision

**Apertrust imports darktable's edits now, one edit at a time, as much of each as it can.** Each module instance an edit has on is either imported into its tool or left out with its reason. The rest of the edit imports. Only a history that cannot be read at all imports nothing. The share of each edit that imports grows with each port. Each step is one pull request ([roadmap](../roadmap.md#importing-darktables-edits)). Built: the ratings, labels and metadata fields below, the decoders' interface with Exposure's, `temperature`'s, `channelmixerrgb`'s and `rgbcurve`'s decoders, and the mapping table's types with `ProcessingTool::unbind`, `ProcessingTool::instance_of` and `check::round_trip`. The rest is planned.

### What is imported

- **The source** is darktable's `.xmp` beside the photo (`IMG.ARW.xmp`), read through the XMP layer ([0050](0050-our-own-xmp-layer.md)). The sidecars of darktable's duplicates (`IMG_01.ARW.xmp`) wait for virtual copies.
- **The end state of darktable's history:** the entries up to `history_end`, and of each module instance the last of them. The entries after the end are darktable's undone steps and are not read.
- **A tool's values are read as darktable stores them.** Each module's parameters are decoded at their version by its operation's decoder, through darktable's `legacy_params` chain, up to the version Apertrust ports. Then the tool's own mapping table turns them into the tool's controls, so the photo renders as it does in darktable.
- **A module is matched to a tool by the parameters the tool owns** ([0004](0004-tools-for-people-operations-for-algorithms.md), [0028](0028-tools-bound-to-operations.md)), never by id. Tool, control and option ids are Apertrust's own; the operations, their parameters and the stored values stay darktable's ([0136](0136-ids-follow-the-interfaces-english-words.md)).
- **The import's contract** is [the mapping](../tools/darktable-mapping.md): each control's darktable `module.parameter` and its value mapping, which a test generates and checks. Built, the test probes each tool's real binding control by control; planned, it walks every tool's mapping table instead (step 51.5).
- **A module darktable's history has off** keeps its parameters. It is imported as its tool off with its values kept, its on state taken from darktable's `enabled` ([0115](0115-turning-a-tool-on-and-off-a-rocker-at-its-headers-start.md)). This covers a module on by default, such as exposure or temperature. An always-on module, rawprepare, demosaic, colorin or colorout, is never off in darktable. A module off renders nothing, so what cannot be taken from it is dropped quietly, never listed as left out. That covers:
  - a module off with no tool;
  - an off instance past the first;
  - the blend of a module off (its tool imported off with its values, unmasked);
  - an off module's values that cannot be decoded (its tool off at its defaults).
- **A module missing from the history** is read as darktable reads it (`dt_dev_read_history_ext`). darktable turns some modules on by default for the photo (its `default_enabled`): those are on at their defaults. Every other is off. So a tool on by default in Apertrust is imported off where the edit lacks its module, as AgX is in an edit without agx.
- **A module left out** leaves its tool as the history would without that module: on at its defaults where darktable turns it on by default, otherwise off. So leaving out a masked AgX never leaves Apertrust's default AgX on beside the tone mapper the edit uses.
- **darktable's hidden modules** carry no edit of their own and are accepted as Apertrust's pipeline has them: `gamma` (the display encoding) and `finalscale`. The masks a `mask_manager` entry holds are read only with the modules whose blend uses them, which are left out until layers.
- **The import is one history step:** one batch with a step for each tool it sets, as every change on several tools is ([0078](0078-undo-redo-and-the-edits-history.md)). The History tab shows it as one line. It has a source of its own, `StepSource::Darktable`, and the note "Imported from darktable" (`history-imported-darktable`). Where something was left out or reordered, the note is a message of its own. Its arguments carry each left-out module and its reason, and each reordered module. So the log keeps them, and the History tab shows them after the photo reopens. It comes after a new photo's default steps, and Undo takes it back whole. An import that would change no tool adds no batch; the photo's fact still reports what was left out.
- **Ratings, colour labels, keywords and darktable's metadata fields** are read either way, whatever the edit's modules. They are read while a photo has no `.apxmp` and copied into the `.apxmp` the first time Apertrust writes one: Title, Description, Creator, Publisher and Rights as their Dublin Core properties, the notes into Apertrust's Notes, and the version name into the virtual copy's name ([0110](0110-the-metadata-tool-groups-after-exif-and-iptc-metadata-as-values-beside-the-edit.md)). Built for the ratings, labels and metadata fields; the keywords come with the library's step 15.

### The mapping lives in each tool

Each tool's mapping is declared in the tool itself. Nothing central knows any one tool.

- **One table per tool,** declared in the tool's module (`crates/tools/src/processing/<tool>.rs`) as `ProcessingDefinition::mapping`, a `&'static [Mapping]`. Each row pairs a control with the darktable `module.parameter` it binds (`Owned`), and gives its transfer (`Map`). There are three kinds of transfer:
  - `Map::Same`: the value as it is.
  - `Map::View { to_darktable, from_darktable }`: a pair of pure functions, Apertrust's value to darktable's and back, as a percentage to a factor.
  - `Map::Choice(&[(option id, darktable value)])`: a choice's options against darktable's stored values.
- **The forward binding and the reverse are both derived from that table.** `mapping::bind` gives `bind`, and `mapping::unbind` gives `ProcessingTool::unbind`. A tool whose table covers every control writes neither by hand.
- **Hand-written parts:** a tool whose binding has logic beyond the table writes those parts by hand, such as follow writes ([0031](0031-views-and-curves-of-the-same-stored-values.md)), values computed from the photo, or a parameter relative to `base`. Its `bind` and `unbind` call the table's for the rest. The round-trip test, darktable's values to Apertrust's and back to darktable's, holds the hand-written parts to the table.
- **Per operation:** the decoder of darktable's blob, every version with `legacy_params`, is in the operation's crate.
- **Central, with no knowledge of any one tool:**
  - the importer, which reads the history, decides what is left out and then asks each tool to map its parameters;
  - the table of modules Apertrust never ports;
  - the generated mapping document, which walks every tool's table.

### What is left out, and why

The gate decides module by module. Each module instance on at the end of the history is imported or becomes a `darktable_edit::LeftOut { operation, reason }`, every one listed, not only the first. A module whose instances are both blended and extra is left out for its blend first.

| `LeftOut` reason | When |
| --- | --- |
| `NoTool(NotYet)` | The module has no tool in Apertrust yet: one not yet ported, or one Apertrust does not know, as a newer darktable's. |
| `NoTool(Never { instead })` | The module is one Apertrust never ports ([tools/README.md](../tools/README.md#the-rules), rule 9): every module darktable marks deprecated, and those that do another's job. `instead` names the tool darktable's `deprecated_msg` points to, where it names one. |
| `Instance` | A second or later instance on, unblended. The first unblended instance in the edit's pipe order is imported. For `rgbcurve`, which Curves runs as three instances ([0140](0140-one-tool-over-several-instances-of-one-operation.md)), the first unblended instance of each of Curves' setups is imported into its tab (Curves' setups, below), and a second instance of the same setup is left out. |
| `Blend` | The instance is blended: its `blendop_params`' `mask_mode` is not darktable's off (0). This covers a drawn or parametric mask, a uniform blend, and any blend mode or opacity. Applied to the whole photo it would be worse than left out. |
| `Version { version }` | A parameter version has no decoder, as a newer darktable's would. |
| `NotPorted { what }` | The module holds a value whose processing is not ported, as highlight reconstruction's reconstruct in LCh is, or one its tool fixes at another value, as colour calibration's saturation versions 1 and 2. The whole module is left out, not that value alone. |
| `ToneMapper` | A tone mapper on after the one kept ([0033](0033-one-tone-mapper-per-edit.md)). Of the unblended tone mappers on, the first in the edit's pipe order is kept: it is the one that takes the scene-referred data a tone mapper is made for. |
| `Unreadable` | The module's parameter blob cannot be read. |

**Curves' setups.** Curves' tabs are darktable's rgb curve setups ([curves.md](../tools/curves.md#darktables-edits)), so each `rgbcurve` instance on in the edit is imported by its setup (planned, with Curves):

| darktable instance | Curves' tab |
| --- | --- |
| Linked channels, preserve colours luminance, max RGB, average RGB, sum RGB, norm RGB or basic power | Luma, the preserve colours choice kept with no row |
| Linked channels, preserve colours none | RGB |
| Independent channels | Red, Green and Blue |

- **The first unblended instance of each setup,** in the edit's pipe order, is imported into its tab.
- **A second instance of the same setup** is left out as `Instance`, until layers ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md), Phase 4).
- **Instances in another order** than Luma's, RGB's, then Red, Green and Blue's are imported in Curves' order and named reordered, as a module moved is (the module order, below).
- **A blended instance** is left out as `Blend`.
- **An instance on at every default,** its curves straight, in the RGB or the Red, Green and Blue setup, is imported as its tab at the defaults. Curves does not run that tab ([0140](0140-one-tool-over-several-instances-of-one-operation.md)). darktable's instance turns negative channels to 0 and Curves keeps them. That is a departure in pixels with a negative channel alone, which the import does not name.
- **An instance off,** beside instances on, is dropped quietly, never listed as left out: it renders nothing, and Curves has one on state for all its tabs. Curves is imported off, with the values of the first instance of each setup, only where every instance imported is off.
- **A value the setup never reads,** a linked instance's green and blue curves and an independent instance's preserve colours, is not kept (the round trip's second exception, below).

A history that cannot be read at all, its XMP or its history's structure, imports nothing: `apertrust_library::darktable::history` fails, and the photo reports `Unreadable`.

**The module order.** Apertrust runs darktable's v5.0 order ([0022](0022-pipeline-order-and-the-default-pipeline.md)). An edit stores its own order: one of darktable's built-in lists, or a custom `iop_order_list`, named by `iop_order_version`. The modules imported always run in Apertrust's order. Where the edit's order puts them in another relative order, the gate names the fewest that moved: the modules imported, less the longest run of them in the same relative order in both lists. Those are `ImportedEdit::reordered`, imported and told with the left-out modules, since they render differently. An edit at the v5.0 order never has any; an older built-in or a custom order has some only where it moves the modules the edit uses. Curves' instances imported in another order than its own are reordered too, its tool named once.

**Masks, extra instances and custom module order** wait for layers ([0034](0034-layers-masked-tool-instances-in-a-fixed-order.md), Phase 4). Until then they are left out or reordered as above. Layers evaluate range masks once per layer and keep a fixed order, while darktable evaluates its masks per module on that module's input. How these map onto layers is settled with layers.

**darktable's two references.** White balance's and Colour calibration's processing is darktable master's ([0027](0027-both-of-darktables-white-balances.md)). Their decoders read every version 5.6.2 stores and master's (`temperature` 5, `channelmixerrgb` 4), and migrate an edit from 5.6.2 by master's `legacy_params`. Every other operation reads the versions of the reference release, 5.6.2 ([0003](0003-the-reference-is-darktables-latest-stable-release.md)).

### Telling the person

What was left out is always told, never only logged. The wording and the look are the UX design's, on the wireframe.

- **The Viewer, as the photo opens:** one line saying the edit was imported from darktable with something left out, closable, with Details listing each left-out module, each reordered one, and its reason. Built with the app's step, 51.10.
- **The History tab:** the import's line keeps a standing note that something was left out, its tooltip the same list, read from the batch's note in the log. Built with the app's step, 51.10.
- **The CLI:** `apertrust-cli darktable import --check` lists them (step 51.9).
- **The Browser:** a mark on the thumbnail of a photo whose import left something out, with its words for screen readers. Planned later, with the Photos tab's marks ([gui.md](../gui.md#the-photos-tabs-marks)), not one of the 51 steps.

An edit imported whole shows nothing but the History line's usual "Imported from darktable".

### Where each piece lives

| Piece | Crate and module | Types | Why there |
| --- | --- | --- | --- |
| The decoders | Each `apertrust-op-<id>`, `src/darktable.rs`, reached through `Operation::darktable_params` | `apertrust_plugin::darktable::{DarktableParams, DarktableParamsError}`; out, `ParamValues` | A blob's layout and its versions belong to the operation, next to its schema. The engine, the CLI and the harness reach operations only through the interface ([0020](0020-operations-as-native-plugins-one-crate-each.md), [0021](0021-the-operation-interface.md)). |
| The mapping table type | `apertrust-tools`, `mapping` | `Mapping`, `Map`, `mapping::bind`, `mapping::unbind`, `Unbound`; `check::round_trip` | The tools crate has no operation crates and needs none: a row names its parameter as `Owned`, by the operation's and parameter's names ([0028](0028-tools-bound-to-operations.md)). It depends on no library, engine or operation crate. |
| Each tool's table | `apertrust-tools`, `processing/<tool>.rs` | `ProcessingDefinition::mapping`; `ProcessingTool::unbind`, provided from the table | A tool and its mapping to darktable are one concept, in one module ([0119](0119-code-organised-by-concept-for-people-to-read.md)). |
| Reading the history | `apertrust-library`, `darktable` | `DarktableHistory`, `DarktableEntry`, `Blend`, `ModuleOrder` | Parsing XMP needs no GPU, operation or tool, and the library already reads the `.xmp` ([0050](0050-our-own-xmp-layer.md)). The library never depends on the engine, the tools or the plugin crate ([0054](0054-four-layers-for-the-librarys-code.md)). |
| The gate | `apertrust-engine`, `darktable_edit` (pure) | `read(history, operations, tools, image) -> ImportedEdit`, with `tools`, `left_out: Vec<LeftOut>` and `reordered`; `LeftOut { operation, reason }`, `Reason`, `NoTool`; the table of modules never ported | The engine is the one crate that may depend on the library, the tools and the plugin crate together. |
| The command | `apertrust-engine`, `session/darktable_edit.rs` | `Command::ImportDarktableEdit`, `StepSource::Darktable`, `Photo::darktable_edit` | A concept of the session ([0119](0119-code-organised-by-concept-for-people-to-read.md)). |
| The CLI | `apertrust-cli`, `darktable` | `apertrust-cli darktable import FILE... [--check]` | It goes through the session, as `edit` and `history` do. `import` stays the card import's ([0085](0085-import-in-folder-mode.md)). |
| The comparison | `apertrust-golden`, `darktable_edits` | `apertrust-golden darktable-edits` | The harness renders darktable-cli's side ([0061](0061-golden-image-tests-against-darktable-cli.md)). |

### The rule that keeps pages importable

**Every darktable parameter value a ported module can store must survive the round trip through its tool:** `bind(unbind(p)) == p`, at every version its decoder reads. There are two exceptions:

- A value whose processing is not ported (`NotPorted`): the import leaves out the module holding that value, naming it, until it is ported.
- A value the module's setup never reads, which renders nothing: the tool does not keep it, and the round trip compares the values the setup reads. The first such values are rgb curve's: a linked instance's green and blue curves (their nodes, node counts and interpolations) and an independent instance's preserve colours, which Curves does not keep.

A page of Apertrust's own design ([0131](0131-tones-a-tool-of-apertrusts-own.md)), Exposure's say, may regroup, relabel or hide controls, but never lose a value darktable can store. `check::round_trip`, over each table row's range and choices and every decoded fixture, holds each tool to the rule ([tools/README.md](../tools/README.md#the-rules), rule 15). The mapping document's diff shows any change to a mapping in review.

### Entry points

- **A photo with a darktable `.xmp` that holds a history and no `.apxmp`.** The session reads the history as the photo opens and runs the gate. It reports the result on the photo's fact `Photo::darktable_edit`, an `Option<DarktableEdit>`: none where there is no darktable history; `Imported(DarktableImport)` where it imported by itself; `Offered(DarktableImport)` where it did not, the photo having an `.apxmp` or being open for viewing only; or `Unreadable`. A `DarktableImport` holds the tools set, the left-out modules with their reasons and the reordered ones. The edit is imported by itself, as one batch after the default steps, noted "Imported from darktable", so one Undo takes it back whole. Nothing asks first: the edit is already the person's own work. A photo open for viewing only is not imported.
- **`Command::ImportDarktableEdit`** imports the open photo's darktable edit as one undoable batch, leaving out what the gate leaves out. It is refused where the photo has no darktable history or an unreadable one, and while the photo is open for viewing only.
- **`apertrust-cli darktable import FILE... [--check]`** writes each photo's `.apxmp` with the imported batch, as the app's session would. It skips a photo that already has one. Each photo's line lists the tools imported, then every left-out module with its reason and every reordered one. `--check` writes nothing and lists the same.

### Open, for the maintainer

1. On a photo that already has an `.apxmp`, may the import replace the edit's tools as one undoable batch, or never?

## Options considered

- **All or nothing:** an edit imports only when every module it has on is in Apertrust, else it is refused whole. An edit with one unported module, a second instance or one mask would lose everything else the person did, and most edits made over years have one. The photo would open unedited, which is further from the person's edit than the rest of it imported.
- **Leaving out only the value not ported, keeping the rest of its module:** the module would render as neither darktable's nor its defaults. One rule for every reason, the whole module as if missing, is simpler to tell and to test.
- **Applying a blended module to the whole photo:** a local adjustment spread over the whole photo is usually worse than none.
- **Refusing an edit whose order moves the modules it uses:** the same cost as all or nothing for a difference that is often small; the modules are imported in Apertrust's order and named.
- **Listing a module off with no tool as left out:** it renders nothing, so nearly every older edit would warn about a difference that does not exist.
- **Keeping the last tone mapper, or the one darktable's workflow setting names:** the last maps data already mapped, and the setting is darktable's, not the edit's.
- **Waiting until every first-pass module is ported:** darktable users would get nothing until Phase 3 ends, though many of their edits use only the tools already built.
- **No import, only ratings, labels and keywords:** a darktable user's past work would not carry over, though the ports decode darktable's parameters anyway.
- **Writing darktable's edits back:** darktable's binary parameter blobs and history make it close to impossible, and nothing needs it.
- **The decoders in the golden harness, or in a crate of their own:** the harness is not shipped. A separate crate would split each operation's knowledge of its parameters in two and add a crate for no boundary ([0065](0065-names-and-crates.md)).
- **The gate in `apertrust-library`:** the library may not depend on the tools or the plugin crate.
- **A central mapping file** for every tool: it would drift from the tool, and it would split one concept, a tool and its binding, across two places ([0119](0119-code-organised-by-concept-for-people-to-read.md)).
- **Asking before importing, or importing only from a menu item:** the edit is the person's own, and one Undo takes the import back, so a question on every photo would only slow opening a darktable folder.
- **Matching a module to a tool by id:** ids follow Apertrust's labels, not darktable's names ([0136](0136-ids-follow-the-interfaces-english-words.md)).

## Consequences

- Every operation crate decodes every parameter version darktable can store, through its `legacy_params` chain. Each decoder is tested against the golden cases' sidecars and against darktable's own values, and the golden harness reads its cases' parameters through these decoders.
- Each tool declares its mapping table, its `bind` and `unbind` derived from it but for the hand-written parts, and gains a round-trip test, and a redesigned page keeps every value darktable can store. Options darktable lists on no photo, kept for old edits, come with the import where their processing is ported ([tools/README.md](../tools/README.md#the-rules), rule 8).
- Each port spec lists the parameter versions its decoder reads. The agent kit's `port-module` and `tool-bindings` skills gain the decoder and the round trip.
- The comparison over darktable's integration-test edits and the corpus renders only the edits imported whole, nothing left out or reordered, within the whole-pipeline tolerance ([0062](0062-the-whole-pipeline-comparison.md)). It reports how many import whole, how many in part, and each left-out module's reason across them.
- The Library and folder mode show darktable's ratings, labels, keywords and metadata fields from the start, once steps 14 and 15 are built.
