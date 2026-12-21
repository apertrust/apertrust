# 0154. Find a setting filters every page

## Context

Settings showed one page at a time, so Find a setting marked what it found in two steps. A page tab with no match was dimmed. On the page shown, the matching rows' labels were underlined ([0096](0096-workspaces-as-files-hidden-tools-and-finding-a-tool.md) does the same for tools). On a page of twenty rows with one match the underline is easy to miss, and a match on another page needed a click on its tab to be seen.

Settings now shows every page in one scrolling list, a section for each page under its title, and a tab scrolls the list to its section. Find a setting filters that list, so a person sees every match at once. This record replaces the earlier one in place, which filtered the page shown alone; `docs/gui.md` (The Settings dialog) has the drawing.

What constrains it:

- **What you see is true** ([0001](0001-what-apertrust-is-the-principles.md)). A row left out while something is typed must come back whole, with its value, when it is cleared; nothing is set or reset by filtering.
- **Screen readers hear it.** A filter that changes the list silently is invisible to them; the Slider popup says what its keys did in a polite live region (`docs/gui.md`, The slider popup).
- **A tab means one thing.** It chooses a page and scrolls to its section; a page with no section has nothing to scroll to.

## Decision

**While Find a setting holds anything, the list draws only the rows and lines that match it, and underlines nothing.** They sit under the titles of the pages and groups that still hold one. The underline is removed (`SettingRow::matched` and the lines' own marks). With the others gone it marks nothing the filter has not shown.

- **Every page is filtered,** by the same text, and a page with no match has no section. Its tab is drawn in the disabled colour, as a page that holds nothing yet is but with no tooltip, and **choosing it does nothing**: the page chosen stays, as it does for a page that holds nothing yet. A person who typed the wrong word sees every tab dimmed and the list saying "No setting matches".
- **While Find a setting holds anything no tab is lit.** The pages with a match are drawn available, in the text colour and not the accent. The others are in the disabled colour, so the two read apart. The first tab pressed (or Ctrl+Tab) lights its page. Clearing the field lights the page chosen again. A search is not a page chosen, so nothing in the accent suggests the list is still on one. The arrows, Home and End pass the dimmed tabs by, as a click on one does nothing.
- **The page chosen** is the tab that is lit, and it is the section at the top of the list, so it can change as the list scrolls. Scrolling keeps the page in `settings_window.page`, as a tab does, so the window opens on the section last chosen or scrolled to. Changing the query takes the list back to the chosen page's section where it still has one, and leaves the list where it is where it has none.
- **The list keeps the chosen section in place** as the content above it grows, the graphics card listing and Storage's sizes arriving after the page opens, until the person scrolls by hand.
- **Order and place stay.** A shown row keeps the order and the group it has with nothing typed; no match is moved up or out of its group.
- **A group with no match loses its title.** In Storage that goes for Folders and In the cache, whose lines are drawn by hand. Only a line that matches is drawn. The line that says there is no cache, which is no row, is not drawn while filtering. A refused Clear's words stay while a Clear is drawn, being its answer.
- **Processing's In use and waiting lines** are drawn only where their label or note matches (the waiting line, its words or its button's).
- **Android draws no graphics rows** (one card and API, no helper), so Find a setting neither matches nor counts them there; the Hardware acceleration group has no lines to search either.
- **An empty list** shows nothing but the announcement, "No setting matches". An empty query shows everything as usual.
- **The count is announced** in a polite live region with no drawing, "3 settings match" or "No setting matches", in each language's plural forms, counting rows and lines on every page.
- **Interface state only.** Filtering changes no setting and no row's value.

**Keys.** Tab walks the rows of every page, in the list's order (about a hundred stops with nothing typed, fewer while filtering), then Help and Close. That is a long way to Close from the top, so the toolbar and the window's end stay close to each other the other way: Shift+Tab from the toolbar's one stop wraps to the last stop of the window (Find a setting where the window's strip has it, then Close, then Help), and Ctrl+Tab and Ctrl+Shift+Tab change the page from anywhere. Escape closes the window where it has a Close. A row on another page that gets the focus scrolls the list to it, and the list then chooses that page's tab. This is the cost of one list. It is the reason a person who wants only one page uses its tab and the arrow keys.

## Consequences

- Escape clears the field as before, which brings every row back.
- Not built: Find a setting does not search group titles, choice options or adapter names; each is a gap of its own.
- Not built: limiting Tab to the section in view. It would keep Tab short, but a focus that leaves the section has to scroll the list anyway, so the two would argue.
- `docs/gui.md` (The Settings dialog) states the form, and the keys above are tested in `crates/app/src/settings_dialog/tests.rs`.
