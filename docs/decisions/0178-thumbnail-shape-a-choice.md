# 0178. Thumbnail shape, a choice

## Context

A thumbnail can sit in its cell's square in two ways: whole, or filling the square. A switch names only the second. With it off, each picture still sits in a square, fitted at its bottom centre, so the label misleads. A third view, Photo's shape, is planned ([#2440](https://github.com/apertrust/apertrust/issues/2440)), and a switch has no place for it.

## Decision

**Settings › Photos › Thumbnails holds Shape, a choice of how a thumbnail sits in its cell's square, first in the group and applied at once.**

- **Key:** `browser.thumbnail_shape`, the app's.
- **Values and labels:**
  - `fit_in_square`, **Fit in square**, the default: the picture whole, its shape kept, at the bottom of its square;
  - `fill_square`, **Fill square**: the picture fills its square, cut evenly at its longer sides. The cell asks for a thumbnail half as large again, and the rings hug the square.
- **Control:** a segmented choice, as [settings.md](../settings.md) draws a choice of two to four short options. The row's tooltip says what each value does.
- **`--conf browser.thumbnail_shape=fill_square`** sets it for one run, the row drawn disabled meanwhile.
- **Photo's shape** (planned) is a third value of the same row.

## Options considered

- **A switch for Fill square:** its off state has no name, and a third view would need a second control whose states overlap with the first's.
- **A combo box:** it hides the other values until opened, and two or three short options fit side by side.
- **Segments of icons alone, as Customise Workspace's:** no icon says these views plainly, so a person would have to hover each to learn it.

## Consequences

- **The app:** `apertrust_ui::components::ThumbnailShape` is the setting's type. The Browser asks for thumbnails and draws each cell by it.
- **The key is renamed, not migrated:** formats stay version 1 until the first release.
- **The docs:** [gui.md](../gui.md#the-cell) says how each value draws a cell, and [settings.md](../settings.md) lists the row.
