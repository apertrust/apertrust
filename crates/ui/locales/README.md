# Locales

The interface's words, as [Fluent](https://projectfluent.org) messages, one folder per language (`docs/gui.md`, Translation). `src/i18n.rs` compiles them in.

| Folder | Language | Status |
| --- | --- | --- |
| `en-GB` | British English, the source | Written with the code |
| `en-US` | American English | An overlay of `en-GB`: only the messages it spells differently |
| `uk` | Ukrainian | Complete; a draft, not yet reviewed by a native speaker |
| `pl` | Polish | Complete; a draft, not yet reviewed by a native speaker |
| `de` | German | Complete; a draft, not yet reviewed by a native speaker |

American English is not a copy. Its `ui.ftl` and `tools.ftl` hold only the messages whose words American English spells differently (colour → color, grey → gray, centre → center, -ise → -ize, cancelled → canceled, licence → license), with en-GB's ids, variables, selectors and access keys; every other message is en-GB's. Nothing is reworded but the one word American English says differently, anticlockwise → counterclockwise, and proper names, file formats and darktable's identifiers stay. darktable's module names are American upstream, so where en-GB writes one in British spelling, en-US writes darktable's: Color Calibration. The tests fail on an en-US message en-GB lacks, on one that copies en-GB's, on one whose variables differ, and on an en-GB message saying colour, grey or centre that en-US leaves so.

The pseudo-locale (`en-XA`) has no folder: it is English, accented, 40% longer and in brackets, made at run time to show clipped text and strings that escaped translation.

## Adding a message

- Write it in `en-GB/ui.ftl` under its group, with an id that says where it appears: `action-…`, `tab-…`, `section-…`, `slider-…`, `unit-…`, `error-…`.
- A tool's words go in `en-GB/tools.ftl`, with the ids its definition in `apertrust-tools` implies (decision 28): `tool-<tool>-title`, `-description` (what it does, the header's tooltip's first line, a utility's too), `-when` (when to reach for it, the tooltip's last line), `-auto_adjust` (its wand's words, for a tool with an auto adjust), `-tab-<tab>`, `-group-<group>`, `-collapsible-<group>`, `tool-<tool>-control-<control>-label`, `-full`, `-promise` and `-option-<option>`, with `-option-<option>-promise` where an option says what it is for (a segmented choice's in place of the row's tooltip, a listed choice's in its list), for a control a follow write may set to its declared fallback `tool-<tool>-control-<control>-fallback`, the notice said as it does (decision 126), for a row with words of its own in one of darktable's modes `tool-<tool>-control-<control>-as-<words>-label`, `-full` and `-promise`, for a computed value, a number the tool's operation computes, `tool-<tool>-computed-<id>-label` and `-promise`, for one of darktable's own settings for a tool, which no edit stores, `tool-<tool>-setting-<setting>-label`, `-full`, `-promise` and `-option-<option>`, for a preset row `tool-<tool>-preset-<preset>-label`, `-full`, `-promise` and `-option-<option>`, its Custom being every tool's `preset-custom` in `ui.ftl`, and for a tool's cursor (decision 104), a picker's, an Adjust photo mode's or an action's, `tool-<tool>-cursor-<cursor>`, its name, an action's cursor's its action's full name by reference, and `-how`, how to use it, which a cursor whose picker's words follow a setting leaves to the picker's. The header's tooltip's shared words are there too: its tags, `tool-tag-<place>`, and for the Guide `tool-kind-<kind>`, `tool-works-<place>`, and darktable's input, process and output lines as `tool-fact-<darktable's words>`, whose Ukrainian and Polish are darktable's own translations, never retranslated. A test in `crates/tools/tests` fails on one missing.
- A setting's row has `setting-<id>-label` and `setting-<id>-help`, its tooltip: what the setting does, in a sentence or two, with no default, range or restart note, which the dialog adds. A test fails on a row with no help in `en-GB`.
- Translate it in `uk`, `pl` and `de` in the same change, with the same variables, and add it to `en-US` only if American English spells one of its words differently. The tests fail on a message or an attribute but `.menu` missing from a language, on one English no longer has, and on one whose variables differ from English's, and list them all at once.
- Let the language choose its own forms: a count is a variable with a selector (`{ $count -> [one] … *[other] … }`), and Ukrainian and Polish add `few` and `many`; German has `one` and `other`, as English does. Never build a sentence from pieces in code.
- Numbers passed as variables are written in the language's format (`1,5` in Ukrainian, Polish and German) and pick its plural form.

## Menu words

An English menu item and a tool's title are in title case; the rest of the interface is in sentence case (`docs/gui.md`, The menu bar, Translation). A menu reads an action's `.menu` attribute first, then its message, so `en-GB` writes `.menu` only where the message differs: `action-copy-edit = Copy edit` with `.menu = Copy Edit`. A message only a menu shows is written in title case itself.

- `en-US` writes `.menu` again with each message it overrides, since its message hides en-GB's attributes.
- `uk`, `pl` and `de` write none, and their menus show their own messages in the sentence case their menus have; a menu never takes en-GB's `.menu`. A language that wants its own menu wording writes `.menu` in its own file.
- A test fails on an English menu item not in title case. Every word starts with a capital but the articles, conjunctions and short prepositions, which stay lower case unless first or last; the list is in `docs/gui.md`, The menu bar, Translation.

## Access keys

The top-level menus' names (`menu-file`, `menu-edit` and the rest) carry an access key: the `&` marks the letter after it, which Alt opens the menu at on Windows and Linux (`docs/gui.md`, The menu bar, Translation; decision 39). The Mac shows no `&`.

- Each top-level menu has one, and no two share a letter within a language, Window's included, though only the Mac has that menu.
- Choose a letter typed without AltGr: in Polish never ą, ć, ę, ł, ń, ó, ś, ź or ż.
- Write `&&` for an ampersand that is shown.
- Where the first letter is taken, mark another: Polish Help is `Po&moc`, since Plik has P.
- Only the top-level menus and a sheet's footer buttons (`sheet-close`, `import-primary`) have one; the menus' items need none. A footer button's is neither the other's nor a top-level menu's in its language, Window's included.
- File's word is also a term, `-file-menu`, and `menu-file` is `&{ -file-menu }`, so a sentence that names the menu uses the term and shows no `&`.

A test fails when a menu lacks an access key, when two share one in a language, or when one needs AltGr; and when a sheet's footer button's is a menu's or needs AltGr.

## Adding a language

A new folder named by its language tag, every message translated, the language added to `Locale` in `src/i18n.rs`, and its alphabet checked against the font (a test draws every message in every language). Right-to-left languages wait for bidirectional layout in egui.
