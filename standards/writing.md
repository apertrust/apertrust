# Writing

How Apertrust names things and writes its documents, commit messages and pull requests. The words for tools, operations, modules and masks are in [tools.md](tools.md#words).

## Names

- **Never name commercial raw editors** anywhere in the repo, including commit messages. Say "commercial raw editors" instead. darktable's own data files, such as the XMP namespaces in its sidecars, stay as darktable writes them.
- **The window's parts are named by their role** (decision 95): the Toolbar, Tools (the Tools panel in prose), the Viewer with its viewer bar and the Browser with its browser bar, and Collections the Photos tab's first tool; never the top, side, central or grid panel, the central or grid bar, or Browse for the tool.
- **Apertrust** is written with a capital A where people read it, and `apertrust` in crates, binaries and identifiers (decision 65).
- **British English** is the source language, in the interface and the docs.

## Documents

- **Documents state what is decided and built now:** no dates of decisions, no who decided, no board cards, no earlier designs. A part not built yet says "planned".
- **The point comes first:** a document, a section and a paragraph open with what the reader needs most, such as the rule, the answer or the result, and the reasons follow.
- **A heading says what its section holds,** in words a reader would search for: "How a tool is bound to an operation", never "Background" or "Notes".
- **Write short paragraphs,** and use lists, tables and headings; add a Mermaid diagram where a flow or structure is easier seen than read.
- **Where each kind of document goes:**
  - `docs/` holds the architecture and the technical decisions: the design docs, written by hand, each area's open questions, the decision records in `docs/decisions/` (decision 66) and the port specs in `docs/ports/`;
  - `standards/` holds the rules for working on the code, and AGENTS.md their short form (decision 158);
  - the API docs are rustdoc's, built by `tools/build-api-docs.sh` into `target/doc`.
- **Working material stays out of this repository** (decision 67): research, deliberation, session reports, product ideas, usability-test notes. What is decided is recorded here.

## A document in two parts

Each area document in `docs/` and each tool page in `docs/tools/` has two parts, so a person can work from the first and an agent, or a person with one question, can find the rest (decision 160).

1. **`## In short`,** right after the title: what someone needs to contribute to the area, readable in about five minutes, at most about 1,500 words. It is not a summary of the second part. It says what the area does and why, the rules a change must keep, how it is put together, where its code lives, what is built and what is planned, and how to check a change. Its sections are `###`.
2. **`## Details`:** the full reference, every fact, number, measurement, type and edge case, with the sections it always had, one level down (`###`, `####`). Its last section is `### Open questions`, where the area has any.

**The rules of the two parts:**

- **The first part may repeat** what the second says, in fewer words; the second stays complete on its own, so nothing is only in the first.
- **No heading in the first part repeats a heading in the second.** GitHub builds a heading's link from its text, so a repeated heading would move the existing links to the first part.
- **A change keeps both parts true:** a change to the area updates the first part where it changes a rule, a module, the state or a check, and the second part always.
- **A document short enough to read in five minutes,** about 1,500 words or fewer, stays one part, with no `## In short` or `## Details`.
- **Fixed shapes keep their shape:** a decision record (Context, Decision, Options considered, Consequences), a port spec, a standard, an index such as `docs/decisions/README.md` and a generated document such as `docs/tools/darktable-mapping.md` have no two parts. A generated document changes through its generator, never by hand.

## Plain sentences

Every document, in every folder, is written for a person to read, in plain language (decision 160). The reference is ISO 24495-1:2023, Plain language, Part 1: Governing principles and guidelines. It defines plain language as wording, structure and design so clear that readers can easily find what they need, understand it and use it. Its four principles are the reference for the rules on this page:

- **Relevant:** a document gives its readers what they need for their task, and leaves out the rest.
- **Findable:** headings, lists and the two parts let them find it.
- **Understandable:** the sentences below let them understand it on the first reading.
- **Usable:** they can act on what it says.

The sentences:

- **One idea a sentence,** with its subject and its verb. A sentence of more than about 35 words, or of more than two clauses, is split.
- **A run of facts goes in a list or a table,** never in a chain of commas and possessives ("its X, its Y, the Z its…").
- **Name the thing** where a pronoun would be several clauses from what it stands for.
- **One word for one thing:** a thing keeps the name it was first given, all through the document, and two things never share one.
- **Active verbs, with the actor named:** "the engine uploads the raw once", not "the raw is uploaded once". A passive verb is kept where the actor is unknown or does not matter.
- **Common words first;** a term of the code is written as code and explained where it first appears.
- **No AI tells:** no contrast that only adds weight ("not X but Y"), no one-line closer repeating the paragraph, no forced triads, no run-up before the point ("Here's the thing"), no inflated words. No em dash: a comma, a colon, parentheses or a new sentence instead; an en dash only in a range of numbers, as in "59–62 ms".
- **A bold lead-in** names the item its bullet or paragraph defines, so the list can be scanned; it is never decoration.
- **A changed document** is checked on the prose it changes, with the humanizer skill where you have it, or against this list, keeping every fact, name, number and link.

## Commit messages and pull requests

- **Short and plain,** written as a person would write them: the style is in `/draft-commit` and `/draft-pr`.
- **Every commit carries a human's `Signed-off-by:`** (`git commit -s`), the DCO (decision 67). An agent never signs off in an AI's name; it adds the maintainer's sign-off only to a commit it makes for him.
- **An `Assisted-by:` or `Co-Authored-By:` trailer** is allowed but never required: AI help is disclosed once, in the README and the AI policy, and every contribution is judged by the same rules.
