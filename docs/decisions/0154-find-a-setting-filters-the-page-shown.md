# 0154. Find a setting filters the page shown

## Context

Find a setting in the Settings window marks what it finds: a page tab with no match is dimmed, and on the page shown the matching rows' labels are underlined, the other rows as they were ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md) does the same for tools). On a page of twenty rows, with one match, the underline is easy to miss. Storage's own lines and Processing's In use and waiting lines, which are no rows, are searched and underlined by the same rule.

What constrains it:

- **What you see is true** ([0001](0001-what-apertrust-is-the-principles.md)). A row left out while something is typed must come back whole, with its value, when it is cleared; nothing is set or reset by filtering.
- **Every page stays reachable.** A page with no match is dimmed and chosen still, as before, so a person who typed the wrong word can see why nothing matched.
- **Screen readers hear it.** A filter that changes the page silently is invisible to them; the Slider popup says what its keys did in a polite live region (`docs/gui.md`, The slider popup).

## Decision

**While Find a setting holds anything, the page shown draws only the rows and lines that match it, under the titles of the groups that still hold one, and underlines nothing.** With the others gone, the underline marks nothing the filter has not shown, so it is removed (`SettingRow::matched` and the lines' own marks).

- **The page shown alone is filtered.** The other pages keep their tabs, dimmed where nothing matches, as now; choosing one filters it by the same text. Nothing reaches across pages: a person who wants another page's match chooses its tab.
- **Order and place stay.** A shown row keeps the order and the group it has with nothing typed; no match is moved up or out of its group.
- **A group with no match loses its title.** In Storage that goes for Folders and In the cache, whose lines are drawn by hand: only a line that matches is drawn, and the line that says there is no cache, which is no row, is not drawn while filtering. A refused Clear's words stay while a Clear is drawn, being its answer.
- **Processing's In use and waiting lines** are drawn only where their label or note matches (the waiting line, its words or its button's).
- **An empty page** shows nothing but the announcement, "No setting matches". An empty query shows everything as usual.
- **The count is announced** in a polite live region with no drawing, "3 settings match" or "No setting matches", in each language's plural forms. It counts rows and lines on the page shown.
- **Interface state only.** Filtering changes no setting and no row's value.

## Consequences

- Escape clears the field as before, which brings every row back.
- Not built: Find a setting does not search group titles, choice options or adapter names; each is a gap of its own.
