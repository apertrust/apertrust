# 0135. Colour Balance, Filmic, Primaries, Curves and Levels, named without RGB

## Context

A tool takes its darktable module's name in British spelling (`docs/tools/README.md`, rule 1). Two of those names carry "RGB" only to tell darktable's module from an older one darktable keeps beside it: color balance rgb from the Lab-based color balance, and filmic rgb from the first filmic. Apertrust includes neither older module, so the suffix tells a photographer nothing. A third, rgb primaries, carries it as a prefix to a word that already says what the tool moves: its primaries. A fourth, rgb curve, names one curve in one of three setups, where Apertrust's tool applies five curves at once, one of them on the red, green and blue channels together ([0140](0140-one-tool-over-several-instances-of-one-operation.md)). A fifth, rgb levels, names the channels its levels act on, where Apertrust's tool applies a luminance tab beside the red, green and blue ones ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)).

## Decision

**Colour Balance RGB is named Colour Balance, Filmic RGB is named Filmic, RGB primaries is named Primaries, RGB curve is named Curves, and RGB levels is named Levels,** wherever the interface names it. That covers:
- a tool's header;
- Filmic's segment of Dynamic Range's Method row ([0142](0142-dynamic-range-one-tool-with-a-method-row.md));
- its message ids' text;
- the Tools panel's lists, menus, history items and the workspace editor.

- **Rule 1's exception:** "RGB" is dropped from a darktable module's name when it only tells that module from an older one Apertrust does not include. Primaries drops it because "primaries" alone says what the tool moves, the red, green and blue primaries, as its header's tooltip says. Curves drops it and takes the plural because its five tabs, Luma, RGB, Red, Green and Blue, apply at once, each one of darktable's rgb curve setups ([curves.md](../tools/curves.md)); "RGB" names one of its tabs. Levels drops it because its four tabs, Luma, Red, Green and Blue, apply at once, Luma on luminance rather than the three channels ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)).
- **The ids follow the names** ([0136](0136-ids-follow-the-interfaces-english-words.md)): the tools `colour_balance`, `primaries` (its id is already so), `curves` and `levels`, and Filmic the method `filmic` of `dynamic_range`, with its page's ids under the prefix `filmic_` ([0142](0142-dynamic-range-one-tool-with-a-method-row.md)). Their message ids, action ids and the sidecar's names change with them. **What does not change:** the operations' names (`colorbalancergb`, `filmicrgb`, `primaries`, `rgbcurve`, `rgblevels`), and darktable's module names in port specs and provenance.
- **Search still finds them by darktable's words:** the Tools panel's search matches darktable's module name and aliases (`docs/gui.md`, Matching and order), so "color balance rgb", "color grading", "filmic rgb", "rgb curve" or "rgb levels" finds the tool.
- **Built:** Colour Balance, with its page's step 2 ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)), and Primaries: `tool-colour_balance-title` reads "Colour Balance" and `tool-primaries-title` reads "Primaries" in `crates/ui/locales/*/tools.ftl`. Filmic is named so when it is built as Dynamic Range's method (Phase 3). Curves too: `tool-curves-title` reads "Curves". Levels too: `tool-levels-title` reads "Levels" ([0150](0150-levels-four-tabs-over-two-rgblevels-instances.md)).

## Options considered

- **Keep darktable's names.** They match darktable, but the suffix names a difference Apertrust never shows, and search already serves darktable's words.
- **Colour grading for Colour Balance.** The word photographers use, and darktable's own alias, but the tool does more than grade (vibrance, chroma, saturation, brilliance, contrast): the name would describe only its 4 ways tab.
- **Keep RGB curve.** It names one curve in one setup, while Curves applies five curves at once and has a tab named RGB.
- **Keep RGB levels.** It says what darktable's module acts on, the three channels, while Levels' first tab acts on luminance.
- **Keep RGB primaries.** It matches darktable, but "primaries" says what the tool moves without the prefix, and search still finds the tool by "rgb primaries".

## Consequences

- `docs/tools/README.md`'s rule 1 states the exception.
- **The rename is one change:** the Fluent title, the id (decision 136's rename), the tests that read them, and every place in the docs that names the tool change together. So the docs never name a tool the app does not show. A page's file follows the tool's English name: `docs/tools/colour-balance.md`, `docs/tools/curves.md`.
- The wireframe's boards name the tools so.
