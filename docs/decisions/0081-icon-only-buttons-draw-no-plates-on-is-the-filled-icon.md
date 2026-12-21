# 0081. Icon-only buttons draw no plates; On is the filled icon

## Context

Buttons with words show hover and press on a plate (`button`, `button_hover`, `button_pressed`), and the bars' quiet buttons show one only while touched. A tool's header has icon buttons 14 points wide, a control high, 4 points apart. A plate that narrow under the pointer reads as a sliver, not a button. A plate or a box for On beside plate-free neighbours reads as a different control. The question is how an icon-only button shows hover, press and On, the same way everywhere.

## Decision

**An icon-only button (`IconButton`) draws no plate in any state; its icon says it all.** Buttons with words keep their plates: text buttons, the bars' quiet `ToolButton`s.

| State | The icon |
| --- | --- |
| Rest | The outline icon in `text_secondary` |
| Under the pointer | The same icon in `text_strong`; high contrast also draws its 1-point `button_edge` outline round the button, as its other controls do, and keeps it while the button is held down |
| Held down | The icon in `accent_text` (dark #E58A48, grey #F3BD8D, light #A15717, high contrast #E48A47), while pressed only: feedback, never a state |
| On | The icon's filled form: in `accent_text` for a toggle that is on, under the pointer too, a picker while picking and a quad's picker among them; in `text_strong` for a button whose menu is open and for a Toolbar toggle that is on |
| Focused by a key | As at rest, with the focus ring |
| Disabled | `text_disabled` |

- **A toggle that is on is in the accent,** as the cursors' well's chosen cursor is. So On never reads as under the pointer, whose colour is `text_strong`.
- **A button whose menu is open keeps `text_strong`.** It is no toggle, and the menu hanging from it shows that it is open.
- **The Toolbar's toggles keep `text_strong` too,** Browser, Guides and Clipping warnings among them ([0092](0092-the-toolbar.md)). The Toolbar is always in view and its Browser is on by default, so in the accent they would light it at all times. The accent stays for what the photo and the tools are doing (`IconButton::neutral`).
- **Filled forms.** Lucide draws outlines, so each icon an icon button shows On has a filled form, with its closed shapes filled in the icon's colour (`Icon::filled`; `crates/ui/assets/icons`). Examples are the viewer bar's toggles and the quads' pipette and line (`pick-filled`, `line-filled`).

  An icon of lines and dots alone has no shape to fill. It shows On by its colour alone. These icons are ⋯, ⋮, », ☰ (the menu and presets), ＋ and Sort's arrows, and each of them opens a menu. They show it by `text_strong`, as under the pointer, and the menu hanging from each shows that it is open.

  Every toggle has a filled form. A button that opens a menu tells screen readers whether it is open (`pull_down`).
- **The hit area** stays the whole button; nothing grows on hover.
- **The cursors' well** ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)) draws no plates either. It shows the chosen cursor by its icon in `accent_text`, as a toggle's On, but with a heavier stroke and no filled form. A chosen cursor is where a press on the photo acts, one of a group of choices. It is not a toggle that is on.
- The rule is the wireframe's "Controls · icon-only buttons: no plates, the filled icon for On" board. Built in `IconButton` (`crates/ui/src/components/icon_button.rs`).

## Options considered

- **A square plate on hover,** as wide as the button is high: the header's buttons would overlap or need wider gaps, and the plate would still be the only cue many places draw.
- **A plate for On** (`raised` with a hairline, as before): a box beside plate-free neighbours, and two cues for one state where the filled shape already carries it.
- **On in `text_strong`,** a toggle's as a menu's: a toggle that is on, a picker picking or a viewer bar toggle, read as one under the pointer. Kept for the Toolbar's toggles alone, as above.
- **An option between the two styles:** one rule keeps the plate-free look consistent across the app, and an option would double every state to draw, test and document.

## Consequences

- `button`, `button_hover` and `button_pressed` stay for buttons with words; `raised` is no longer drawn behind an icon button.
- A new toggle's icon needs a filled form, or the reason it has none; `Icon::filled` maps it, and the icon rules (`crates/ui/assets/icons/README.md`) hold its file to its outline.
- `Theme::check` holds `accent_text` to the text ratio on every ground a toggle stands on: `panel` (the Tools panel), `surface` (the Toolbar and the bars) and `sunken` (a scope's toggle on its plate, the cursors' well).
- In grey and high contrast, hover brightens little (1.4:1 from `text_secondary` to `text_strong`); high contrast adds its outline, grey relies on the colour.
- Icon buttons drawn apart from `IconButton`, the jobs spinner and the scopes' overlay buttons among them, keep their own looks until they are moved onto it. The exception is a scope's toggle that is on, the scale's or a clipping overlay's: its icon is in `accent_text` on its plate. The Toolbar's actions draw theirs as `IconButton` does, a toggle that is on in `text_strong`.
- `docs/gui.md` (Checkboxes, text buttons and icon buttons; Quieter icons; the tokens) describes the rule, and the `ui-conventions` skill is to describe it.
