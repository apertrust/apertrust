# 0161. A cursor group's list holds its tools' own choices and actions

## Context

[0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) gives each group of the Toolbar's well a list: its cursors, then the group's own settings, which are app settings and never history. Crop's Aspect list, the frame's way up and Orientation's four turns are controls of their tools, in the Tools panel.

A person framing a photo wants those choices where the cursor is: Crop's aspect and way up beside its cursor, and the photo's turns beside Straighten. They are edits, not settings of the well, so they cannot be the group's settings.

## Decision

**A cursor group's list may hold, after its cursors, items a tool declares as data** (`ToolDefinition::well: &'static [WellItem]`, in `apertrust-tools`' `definition::cursor`):

- `WellItem { group, order, entry }`: the group, a place in it (orders 100 apart by convention, as a context menu item's), and what it shows.
- `WellEntry::Preset(id)`: one of the tool's preset rows, shown as its options, with no heading.
- `WellEntry::Action(id)`: one of the tool's actions, an `End::Action`'s id, shown with its icon; one with two states (`Face::Either`) is shown as a choice of its two, with no heading.

**Each item writes exactly what the same control writes in the tool's panel** (built in the app, Crop's with its list and Orientation's drawn by the same code), through the same code path: one change and one history step, and Undo takes it back. A tool runs no code for it, as for its context menu items; the app's registry runs an action as `tool-<tool>-<action>`.

**Choosing an item chooses no cursor and turns no photo mode on.** As the same control in the panel, it ends a picker or photo mode another tool has on. The list closes, as a menu does. An item that cannot act, with the photo taking no edits, the tool hidden or the frame's way up in Freehand, is disabled with its reason.

**The groups.** Crop is a group of its own, between Pick and Geometry, with one cursor, Crop, and in its list Landscape orientation and Portrait orientation, then the Aspect options under a separator, with no headings and no icons. Geometry holds Straighten, later the structure cursors, and Orientation's four turns: Rotate 90° anticlockwise, Rotate 90° clockwise, Flip horizontally and Flip vertically. A non-reading Adjust photo mode's cursor is in Crop or Geometry.

**The groups' own settings stay app settings,** in `[cursors.<group>]`, never history.

**`ProcessingDefinition::check` refuses** a preset row or action the tool lacks, the same entry twice, and a group other than Crop or Geometry, the only two that take items for now.

## Options considered

- **One Geometry group with Crop and Straighten:** Crop's aspect then needs the panel, and the group's list mixes framing with turning.
- **A group's settings bound to tool controls through settings:** a second owner of the parameter, against rule 29, and a setting is never history.
- **The tool's whole row drawn in a popover:** a second panel to keep in step with the first.

## Consequences

- `CursorGroup::Crop` joins the well's order, the Toolbar's fold widths and the well's snapshots change, and `check_cursors` takes Crop or Geometry for an Adjust photo mode's cursor.
- Crop declares its way up and Aspect for Crop, and Orientation its four actions for Geometry. The app draws and runs them from those declarations.
- [0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) says a group's list may hold such items; [cursors.md](../cursors.md) describes the API.
