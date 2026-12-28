# 0162. Tool names in title case

## Context

English menu items are in title case and the rest of the interface in sentence case ([0039](0039-one-top-bar-native-menus-on-the-mac-one-menu-button-elsewhere.md)). A tool's title is a name, as the window's parts are ([0095](0095-the-windows-parts-named-by-their-role.md)), and a menu item that puts it in, "Undo Colour calibration", mixed a name in sentence case with the words of a title-case menu around it.

## Decision

**A tool's title is written in title case in British and American English,** by the rule of the menu items: every word starts with a capital but the articles, coordinating conjunctions and prepositions of four letters or fewer, which stay lower case unless first or last. "Colour Calibration", "Tone Equalizer", "White Balance", "Rotate and Perspective", "Raw Black/White Point". A single word is as it was.

**A tool's name is in title case wherever it is written,** inside a row, a tooltip, a warning or a menu item as in the title: "From White Balance", "Colour Calibration follows these multipliers, but the raw is not prepared for it, so colours come out off. Fix prepares it.". Only the name changes: the rows, groups, tab names, buttons, tooltips, Settings and dialogs around it stay in sentence case. A tool's id stays its English label in snake_case ([0136](0136-ids-follow-the-interfaces-english-words.md)). `.search` words stay lower case.

**Ukrainian and Polish keep sentence case,** as their menus do.

**A menu item that puts a tool's name in reads it as the title is,** "Undo Colour Calibration". `menus::tests::title_case` takes a tool's title as a name no longer, since the title itself is in title case.

## Options considered

- **Sentence case, as before:** a name inside a title-case menu item then mixes two cases.
- **Title case for every label:** rows, groups and tooltips are sentences or short phrases, and stay in sentence case.
- **Title case for tool names only:** chosen.

## Consequences

- The tools' titles in `crates/ui/locales/en-GB/tools.ftl` and `en-US/tools.ftl` are in title case, and the Tools panel's headers, the menus, the History panel and every message that takes a title read it so. The English labels and tooltips that name a tool write the name the same way.
- [gui.md](../gui.md)'s case rule, [tools/README.md](../tools/README.md) and the tools' pages write a tool's name in title case.
