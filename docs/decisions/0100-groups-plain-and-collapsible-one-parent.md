# 0100. Groups: plain, collapsible and options, one parent

## Context

darktable titles a module's rows in two ways: a section label (`dt_ui_section_label_new`), a title over the rows after it, and a collapsible section (`dt_gui_new_collapsible_section`), a title with a chevron that hides its rows ([0029](0029-a-tool-is-darktables-page.md)). How should a definition hold them? Four needs apply:

- Which rows a title covers has to be stated, not implied by their order.
- Screen readers should hear a group named by its title either way.
- A rule about titled rows should be written once for both.
- A tool's first row should sit the same distance under its header whatever it is, a titled one included, as the Export tool's Storage options.

## Decision

**A group is one parent with three kinds,** as a tool is a processing tool or a utility ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)):

```rust
/// A titled set of rows inside a tool's tab.
Row::Group(Group { id: &'static str, kind: GroupKind, rows: &'static [Row], ends: &'static [End] })
pub enum GroupKind { Plain, Collapsible, Options }
```

| Kind | Is | darktable's | Drawn |
| --- | --- | --- | --- |
| **Plain group** | A title over its rows, always open, with no chevron: Export's Storage options and Format options, Colour Calibration's Target | section label | `PlainGroup` |
| **Collapsible group** | A title with a chevron, closed at first but where a utility declares it open, as the Export tool's Global options ([0090](0090-export-as-a-photos-tab-tool.md)), its open state the app's, never the edit's ([0029](0029-a-tool-is-darktables-page.md)) | collapsible section | `CollapsibleGroup` |
| **Options group** | A collapsible group in every way, which a processing tool declares for its own settings, the rows that change how it computes rather than what it does to the photo, named by what it holds (Details, Tonal ranges), marked with a mark before its title, last on its tab's page | collapsible section | `CollapsibleGroup::options(true)` |

- **Every kind holds its rows,** so changing a group's kind is a one-word change to its `kind`, its title's message then the new kind's (below). There is no label row: the rows under a section label, up to the next group or the end of its container, are its plain group's, and rows before a container's first group stay outside any group, as in darktable.
- **Nesting:** a plain group may sit inside a collapsible or options group, as Export's General settings and Per metadata settings will inside Metadata. A collapsible or options group never sits inside another group, and a plain group never inside a plain one. `ProcessingDefinition::check` and `UtilityDefinition::check` refuse any other nesting (`DefinitionError::GroupInGroup`) and a plain group with no rows (`DefinitionError::EmptyGroup`); a collapsible or options group with no rows keeps its meaning, nothing behind it yet, drawn disabled and closed.
- **Options groups come last.** A tool's page has three levels:
  1. its rows outside a collapsible group, open;
  2. its feature groups, closed, each named by its job;
  3. its options groups, closed, each named by what it holds.

  Where the workspace shows main controls first ([0152](0152-main-controls-first.md), planned), only the tool's main controls show. They are drawn from the first two levels: a feature group is a main control or not, whole, and an options group is never one. The rest wait behind More (n), a line at the tool's foot. Pressed, it shows them in their places and becomes Less, after all three levels, the options groups last before it.

  A tab's page is the tool's `before` rows, the tab's, then its `after` rows. Once an options group appears in it, every row after it is one too (`DefinitionError::OptionsNotLast`, naming the first row that is not). A tool may have several, kept together at the end. A utility declares none yet (`DefinitionError::UtilityOptions`). A tool never shows a word such as "Options" or "Advanced" for them (decision 29): only a group carries the mark. The Tone Equalizer's Zones and Colour Balance's Tonal ranges, named by what they hold, are two, the first with header buttons (below).

  Two groups are the exception and keep the title Options:
  - The Colour Equalizer's, after Range shift under every tab. It is darktable's title for its group.
  - Curves', last under every tab, under the pickers. It is a title of Apertrust's own, darktable's rgb curve having no such section.
- **Header buttons:** a collapsible or options group may carry buttons at its header's right end, its `ends`, a line's own `End` ([0107](0107-packed-lines-one-line-row-with-end-items.md)), empty for every group declared without one (`..Group::NONE`). Three are allowed, a `Compute`, a wand that fits the group's options to the photo, a `View`, and an `End::Picker` of a one-shot picker (`Picker::once`), a wand that reads the whole photo, never one that stays on; `ProcessingDefinition::check` refuses any other end, and any end on a plain group, whose title is no button (`DefinitionError::GroupEnd`); `UtilityDefinition::check` refuses any end on a utility's group, which its page never draws. The wand is a compute of the tool (`ProcessingDefinition::computes` counts a group's), its action `tool-<tool>-<id>`, and writes only controls of rows inside its group. The Tone Equalizer's Zones carries a wand and an eye, Fit zones and Show zones (decision 137), and Colour Balance's Tonal ranges a one-shot picker, Fit white point, a wand (decision 138). A tool's Auto adjust, in its header and on the Toolbar, never runs a group's wand.
- **Ids:** a group's id is unique among the tool's groups of every kind and its rows of pickers' labels (`DefinitionError::DuplicateGroup`). Its title's message follows its id and kind: `tool-<tool>-group-<group>` for a plain group, `tool-<tool>-collapsible-<group>` for a collapsible or options one (`messages::group_title`), unless a utility declares its own, so a collapsible group moved into the options renames no message. Collapsible and options groups keep the ids their open state is kept by.
- **Drawing,** in `apertrust-ui`: both kinds share one title type, `group_label_text`'s caption-sized Medium capitals, and, to screen readers, are a group (`Role::Group`) named by the title with its rows inside it, one helper drawing that group for both. A plain group's title is no node of its own; a collapsible group's row stays its button with `expanded` and "N set".
- **The mark:** an options group's row is a collapsible group's with a mark of Apertrust's own before the title. The mark is two tall strokes folded into a shallow > (`Icon::OptionsGroup`, `CollapsibleGroup::options`). It is 14 points, as the header's icon buttons' icons are, 3 points from the title and in its colour. It is part of the row and never a button. It has no hover or press of its own, and a press on it opens or closes the group as one on the title does. To screen readers the button is named "title, options" (`group-options-name`) and a tooltip starts "Options: " (`group-options-tip`).
- **Drawing the buttons,** `CollapsibleGroup::ends`: they sit before the chevron, after the warning button. Each is an end item drawn as a line draws it, a button of its own with its tooltip, accessible name and focus stop after the header's. So the header has a mark on the left and buttons on the right. The row stays one button for opening and closing. A press on a header button, a disabled one too, never opens or closes the group. The one pressed comes back in `GroupOutput::end`. A wand is disabled while the tool cannot read the photo, as a line's compute is.
- **The first-row rule:** a group that is the first row of its container, a tool's body, a tab or a group, draws no space above itself. Elsewhere a plain group keeps 8 points above it (`spacing.m`) and a collapsible group 4 (`spacing.xs`). So the gap above a tool's first row is the same in every tool, whatever the row: 4 points under its header, or 8 under its tab strip. The container tells its first row, never the tool. The app's one page drawer passes `first` to `PlainGroup` and `CollapsibleGroup` when nothing is drawn yet in the container, rows the photo hides or a mode leaves out not counted.
- **"Group label"** now means a plain group's title.

## Options considered

- Two rows kept, the label given a list of the rows it titles: still two kinds of row, every rule written twice.
- Every group collapsible, a plain group one that cannot close: a chevron and a focus stop on a title that does nothing.
- A flag on every group (`Group { options: bool }`), or on the collapsible kind (`Collapsible { options: bool }`): meaningless on a plain group, or the same meaning in two places and every match on the kind changed.
- One message id for both kinds' titles: a change of kind with no change of message, but every collapsible group's message renamed in every language.
- The first-row rule in each tool, a flag in its definition: the gap then depends on each tool remembering it.

## Consequences

- `apertrust-tools`: `Group` and `GroupKind`; every tool and utility page converted with its rows in the same order, each control still in exactly one row; the checks for nesting, empty plain groups, ids, the options groups' place and a group's ends; `ButtonIcon::Wand`.
- `apertrust-ui`: `PlainGroup` replaces `group_label`; `CollapsibleGroup::first`, `CollapsibleGroup::options` and `CollapsibleGroup::ends`; `Icon::OptionsGroup`.
- The Export tool's first row starts 4 points under its header, as every tool's does.
- [gui.md](../gui.md#tool-panels-from-definitions) describes the groups, their spacing and the first-row rule; [crates.md](../crates.md) the types and components.
