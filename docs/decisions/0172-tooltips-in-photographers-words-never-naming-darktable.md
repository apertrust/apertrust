# 0172. Tooltips in photographers' words, never naming darktable

## Context

A tool's controls keep darktable's labels ([0029](0029-a-tool-is-darktables-page.md)), but for the words the decisions listed under **Labels are unchanged** give, Exposure's Meter at and Place at ([0088](0088-exposures-page-as-redesigned.md)) and those of [0134](0134-mask-names-only-a-layers-mask-a-tools-tonal-map-is-zones.md) among them. The panel explains nothing in text, so a tooltip is where a tool explains itself ([0088](0088-exposures-page-as-redesigned.md)). It has to say what the control does in words a photographer reads at a glance, and it must not ask them to know darktable.

## Decision

**A tooltip says what the control does to the photo, in a photographer's words.** This covers a control's, an option's, a tab's, a picker's and a view's tooltip, a cursor's how, and a tool's header description.
- The effect comes first, then when to use it or which way to move it.
- It is one or two short sentences, about 30 words at most. A header tooltip's description is up to three sentences now, and is planned to become two lines: what the tool does, then when to reach for it, one line each ([0180](0180-the-header-tooltip-at-a-glance.md)).
- A term that stays because it is the label is explained in passing, or the effect is said without it.

**It stays as close to darktable's meaning and wording as that allows.**
- Where darktable's sentence already says the effect plainly, it stays, trimmed of jargon.
- It is rewritten where it repeats the label, describes the maths, runs long or is untrue for Apertrust.

**No tooltip names darktable,** nor gives darktable's word beside a label Apertrust renamed; a label kept from darktable is used as any other word. There is no "(darktable: …)" and no "as darktable does". Two places carry darktable's words instead:
- darktable's module names and aliases stay in Find Tool's search (`.search`, decision 96);
- darktable's Input, Process and Output lines, its facts word for word, without naming darktable. They are in the header tooltip now and are planned to move to the plate at the top of the tool's page in the Guide ([0180](0180-the-header-tooltip-at-a-glance.md)).

**Labels are unchanged.** They stay darktable's, but for the words decisions 88, 134, 137, 138, 141, 146 and 163 give.

**Ukrainian and Polish translate Apertrust's English,** in the words the rest of each language's tools use. darktable's `uk.po` and `pl.po` stay the source for the `tool-fact-…` lines alone.

## Options considered

- **darktable's tooltips as they are:**
  - many say nothing beyond their label ("Black level 0.") or speak in the maths ("how much of the input's red the output's red takes");
  - some run to 60 or 75 words of internal terms, and a few are untrue for Apertrust;
  - a photographer new to the tool learns nothing from them.
- **The effect, then darktable's word in brackets:**
  - it helps only someone who already knows darktable;
  - it adds words to every tooltip;
  - Find Tool's search already finds a tool by darktable's words.
- **Tooltips of Apertrust's own with no tie to darktable's:**
  - a darktable user would no longer recognise the control;
  - the wording would drift from what the processing does, which darktable's text pins.

## Consequences

- `crates/ui/locales/*/tools.ftl`: every tool's tooltip follows this in British and American English, Ukrainian and Polish.
- Decisions 88, 134, 137, 138, 141, 142, 146 and 163 follow this for their tools' tooltips.
- The tool pages' Words sections say their tooltips are Apertrust's, close to darktable's, and quote them.
- `docs/contributing/new-processing-tool.md` follows this.
- A control with no row (decision 126) keeps one short, true tooltip: the locales' test asks every control for its three messages.
