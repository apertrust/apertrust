# 0135. Colour balance, Filmic and Primaries, named without RGB

## Context

A tool takes its darktable module's name in British spelling (`docs/tools/README.md`, rule 1). Two of those names carry "RGB" only to tell darktable's module from an older one darktable keeps beside it: color balance rgb from the Lab-based color balance, and filmic rgb from the first filmic. Apertrust includes neither older module, so the suffix tells a photographer nothing. A third, rgb primaries, carries it as a prefix to a word that already says what the tool moves: its primaries. Other tools carry "RGB" because it says what they edit: RGB curve and RGB levels act on the red, green and blue channels.

## Decision

**Colour balance RGB is named Colour balance, Filmic RGB is named Filmic, and RGB primaries is named Primaries,** wherever the interface names the tool: its header, its message ids' text, the Tools panel's lists, menus, history items and the workspace editor.

- **Rule 1's exception:** "RGB" is dropped from a darktable module's name when it only tells that module from an older one Apertrust does not include. It stays where it says what the tool edits: RGB curve and RGB levels. Primaries drops it because "primaries" alone says what the tool moves, the red, green and blue primaries, as its header's tooltip says.
- **The ids follow the names** ([0136](0136-ids-follow-the-interfaces-english-words.md)): `colour_balance`, `filmic` and `primaries` (the tool's id is already so), their message ids, action ids and the sidecar's names with them. **What does not change:** the operations' names (`colorbalancergb`, `filmicrgb`, `primaries`); darktable's module names in port specs and provenance.
- **Search still finds them by darktable's words:** the Tools panel's search matches darktable's module name and aliases (`docs/gui.md`, Matching and order), so "color balance rgb", "color grading" or "filmic rgb" finds the tool.
- **Built:** nothing yet. `tool-colorbalancergb-title` still reads "Colour balance RGB" and `tool-primaries-title` "RGB primaries" in `crates/ui/locales/*/tools.ftl`; renaming them is planned, one change each, Colour balance's with its page's step 2 ([0138](0138-colour-balances-page-as-redesigned-master-colour-grading-and-zones.md)). Filmic is named so when its tool is built (Phase 3).

## Options considered

- **Keep darktable's names.** They match darktable, but the suffix names a difference Apertrust never shows, and search already serves darktable's words.
- **Colour grading for Colour balance.** The word photographers use, and darktable's own alias, but the tool does more than grade (vibrance, chroma, saturation, brilliance, contrast): the name would describe only its 4 ways tab.
- **Drop "RGB" from every tool's name.** RGB curve and RGB levels would lose the word that says what they act on.
- **Keep RGB primaries.** It matches darktable, but "primaries" says what the tool moves without the prefix, and search still finds the tool by "rgb primaries".

## Consequences

- `docs/tools/README.md`'s rule 1 states the exception.
- **The rename is one change, planned:** the Fluent title, the id `colour_balance` (decision 136's rename), the tests that read them, and every place in the docs that names the tool, together, so the docs never name a tool the app does not show. `docs/tools/colour-balance-rgb.md` becomes `colour-balance.md`, a page's file following the tool's English name.
- The wireframe's boards name the two tools so.
