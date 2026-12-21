# Writing

How Apertrust names things and writes its documents, commit messages and pull requests. The words for tools, operations, modules and masks are in [tools.md](tools.md#words).

## Names

- **Never name commercial raw editors** anywhere in the repo, including commit messages. Say "commercial raw editors" instead. darktable's own data files, such as the XMP namespaces in its sidecars, stay as darktable writes them.
- **The window's parts are named by their role** (decision 95): the Toolbar, Tools (the Tools panel in prose), the Viewer with its viewer bar and the Browser with its browser bar, and Collections the Photos tab's first tool; never the top, side, central or grid panel, the central or grid bar, or Browse for the tool.
- **Apertrust** is written with a capital A where people read it, and `apertrust` in crates, binaries and identifiers (decision 65).
- **British English** is the source language, in the interface and the docs.

## Documents

- **Documents state what is decided and built now:** no dates of decisions, no who decided, no board cards, no earlier designs. A part not built yet says "planned".
- **Write short paragraphs,** and use lists, tables and headings; add a Mermaid diagram where a flow or structure is easier seen than read.
- **Where each kind of document goes:**
  - `docs/` holds the architecture and the technical decisions: the design docs, written by hand, each area's open questions, the decision records in `docs/decisions/` (decision 66) and the port specs in `docs/ports/`;
  - `standards/` holds the rules for working on the code, and AGENTS.md their short form (decision 158);
  - the API docs are rustdoc's, built by `tools/build-api-docs.sh` into `target/doc`.
- **Working material stays out of this repository** (decision 67): research, deliberation, session reports, product ideas, usability-test notes. What is decided is recorded here.

## Commit messages and pull requests

- **Short and plain,** written as a person would write them: the style is in `/draft-commit` and `/draft-pr`.
- **Every commit carries a human's `Signed-off-by:`** (`git commit -s`), the DCO (decision 67). An agent never signs off in an AI's name; it adds the maintainer's sign-off only to a commit it makes for him.
- **An `Assisted-by:` or `Co-Authored-By:` trailer** is allowed but never required: AI help is disclosed once, in the README and the AI policy, and every contribution is judged by the same rules.
