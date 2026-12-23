# 0161. A cursor group's list holds its tools' own choices and actions

## Context

[0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) gives each group of the Toolbar's well a list: its cursors, then the group's own settings, which are app settings and never history. Crop's Aspect list, the frame's way up and Orientation's four turns are controls of their tools, in the Tools panel.

A person framing a photo wants those choices where the cursor is: Crop's aspect and way up beside its cursor, and the photo's turns beside Freehand rotation. They are edits, not settings of the well, so they cannot be the group's settings.

## Decision

**A cursor group's list may hold, after its cursors, items a tool declares as data** (`ToolDefinition::well: &'static [WellItem]`, in `apertrust-tools`' `definition::cursor`):

- `WellItem { group, order, entry }`: the group, a place in it (orders 100 apart by convention, as a context menu item's), and what it shows.
- `WellEntry::Preset(id)`: one of the tool's preset rows, shown as its options, with no heading.
- `WellEntry::Action(id)`: one of the tool's actions with two states (`Face::Either`), an `End::Action`'s id, shown as a choice of its two, with no heading.

**Each item writes exactly what the same control writes in the tool's panel** (built in the app, with Crop's list), through the same code path: one change and one history step, and Undo takes it back. A tool runs no code for it, as for its context menu items; the app's registry runs an action as `tool-<tool>-<action>`.

**The items are options of a cursor of the group:** the options of its tool's preset row and its two-state action, not commands of their own. Choosing one writes what the control writes, then chooses the tool's cursor in the item's group, as that cursor's face does: the cursor becomes the active one and, for a photo mode's cursor, its photo mode turns on. Both are one person's choice, so the option is one change and one history step. The line already checked writes nothing and still chooses the cursor. As the same control in the panel, an item ends a picker or photo mode another tool has on. The list closes, as a menu does. An item that cannot act, with the photo taking no edits, the tool hidden or the frame's way up in Freehand, is disabled with its reason and does nothing at all.

**The groups.** Crop is a group of its own, between Pick and Geometry, with one cursor, Crop, and in its list Landscape orientation and Portrait orientation, then the Aspect options under a separator, with no headings and no icons: the options of the Crop cursor. Geometry holds cursors alone: Freehand rotation, Straighten (drawn disabled until it is built), Orientation's four turns, Rotate 90° anticlockwise, Rotate 90° clockwise, Flip horizontally and Flip vertically, and later the structure cursors. A turn is an action cursor (`CursorDoes::Action`), a cursor that runs one of its tool's actions: chosen, it stays chosen until another is, the pointer over the photo is its own icon, the whole pointer, drawn in the system pointer's colours with no crosshair, since a click acts on the whole photo and not at a pixel ([0130](0130-pointers-the-systems-shapes-first-apertrusts-art-where-none-fits.md)), and each click on the photo, a press that moves within the pickers' 6 points ([0105](0105-picker-gestures-a-click-within-6-points-the-pickers-own-kinds.md)), runs the action once as its button in the Tools panel does, one history step, Crop's frame turning with it. A drag pans and turns nothing. Where the action cannot run, the cursor is disabled with its reason and a click does nothing. A non-reading Adjust photo mode's cursor and an action cursor are in Crop or Geometry.

**The groups' own settings stay app settings,** in `[cursors.<group>]`, never history.

**`ProcessingDefinition::check` refuses** a preset row or action the tool lacks, an action with one face, the same entry twice, an item whose tool has no cursor in its group, and a group other than Crop or Geometry, the only two that take items for now. It refuses an action cursor whose action the tool does not run, a second cursor for one action, and one outside Crop and Geometry.

## Options considered

- **One Geometry group with Crop and Freehand rotation:** Crop's aspect then needs the panel, and the group's list mixes framing with turning.
- **A group's settings bound to tool controls through settings:** a second owner of the parameter, against rule 29, and a setting is never history.
- **The tool's whole row drawn in a popover:** a second panel to keep in step with the first.

## Consequences

- `CursorGroup::Crop` joins the well's order, the Toolbar's fold widths and the well's snapshots change, and `check_cursors` takes Crop or Geometry for an Adjust photo mode's cursor.
- Crop declares its way up and Aspect for Crop, which the app draws and runs, each choosing Crop's cursor. Orientation declares its four actions as cursors of Geometry, with no list items.
- [0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md) says a group's list may hold such items; [cursors.md](../cursors.md) describes the API.
