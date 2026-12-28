# 0004. Tools for people, operations for algorithms

## Context

Apertrust ports darktable's processing, and darktable calls both what a person works with and the algorithm behind it a "module". Rust, Slang and wgpu each have a "module" of their own too. One word with several meanings in one codebase confuses people and code alike. What are the two levels called, who owns a parameter, and can a person reach an algorithm directly?

## Decision

**Two terms.**

- A **tool** is what a person sees and works with: in the Tools panel, or in the Import sheet's column, with one header, one page and one ⋯, under one name ([0028](0028-tools-bound-to-operations.md)). It is the parent of two kinds, as darktable's module is of its processing and utility modules ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)).
  - **Everything in the Tools panel is a tool:** the tools that edit the photo, such as Exposure or Colour Calibration, and Collections, Filters, Keywords, Metadata, Export, Scopes, History, Snapshots and the Colour picker.
  - **A tool has one place:** the Tools panel, Export among its utilities ([0090](0090-export-as-a-photos-tab-tool.md)), or the Import sheet, whose one tool is Import, and appears nowhere else ([0086](0086-import-in-a-window-of-the-dialog-host.md)).
  - **A processing tool** edits the photo through operations it binds, as darktable's processing modules (iop) do.
  - **A utility tool,** "utility" for short, edits nothing of its own and has no controls and no operation. Examples are Collections, Scopes, History, Export and the Colour picker, as darktable's utility modules (lib). "Utility" names only that kind of tool, never a second level beside tools.
  - **"Section" names only the Tools panel's block,** a header with its body, in which a tool is shown, never the tool itself.
  - **A processing tool has controls,** and the edit stores them. **Any tool may have settings,** the options darktable keeps in darktablerc, which Apertrust keeps in `settings.toml`, never in an edit. What another tool holds is what it is: view state, such as the folder Collections shows or the Scopes' mode, or the photo's metadata, such as Keywords' and Metadata's fields ([0073](0073-the-photos-tabs-tools-browse-first-filters-in-folder-mode.md)), never controls in the edit.
- An **operation** is one algorithm in the engine, usually a darktable port, with its manifest, schema and kernels ([0020](0020-operations-as-native-plugins-one-crate-each.md)). darktable's own XMP history calls these operations (`darktable:operation`).
- **An MCP tool is always written "MCP tool",** never a bare "tool". The MCP tools are generated from the tools' definitions and the library's commands ([0058](0058-a-native-engine-every-client-through-the-session-protocol.md)).

**"Module" names only darktable's own things and the languages' own modules.**

- **darktable's:**
  - a darktable module, its source (`src/iop`, `src/libs`) and its identifiers (`dt_iop_module_t`, `dt_module_introspection`);
  - its module groups and its utility modules;
  - its strings and data files quoted verbatim;
  - an operation manifest's `darktable_module` provenance field;
  - the `port-module` skill, `/port <module>`, the port spec's template and the "Port a darktable module" issue form.
- **The languages':** Rust's `mod` and "this module" in its doc comments; Slang's `module` declarations; wgpu's and naga's `ShaderModule`, `naga::Module` and `ModuleInfo`.
- **Porting a darktable module yields an operation and a tool.**

**Every operation parameter has at most one owning tool,** and each gets one as its operation's tool is built. A test refuses a parameter owned twice. A parameter with no editing meaning and no darktable widget is fixed at darktable's value, owned by its tool with no control. Until a tool owns it, a parameter of an operation an unedited photo runs is set only through `Command::Set` and `--param`, and stored in the edit as itself ([0028](0028-tools-bound-to-operations.md)).

**Operations never appear in the interface.** There is no Expert tab or direct operation access. Depth comes from inside a tool, its own tabs and collapsible groups ([0029](0029-a-tool-is-darktables-page.md)), never from a second tool. A read-only operation inspector in debug builds may show what each tool set.

**Processing tools sit behind the session protocol.** Clients send their values and the session turns them into operation parameters, so every client, the app, scripts, MCP and a remote interface, sees the same tools ([0058](0058-a-native-engine-every-client-through-the-session-protocol.md)).

## Options considered

- **Keeping darktable's "module" for what a person works with:** darktable's users know it, but it is darktable's word for both levels and the languages' word for a unit of code, so every sentence would need a qualifier. Photo editors, commercial raw editors among them, call these tools, and the interface speaks the person's language.
- **Keeping "tool" for MCP alone:** an MCP tool is a protocol's entry point, generated from a tool's commands. Writing "MCP tool" in full keeps the two apart at the cost of one word.
- **"Adjustments":** Collections, Scopes and History adjust nothing.
- **"Panels":** the Tools panel is a panel, and a floating panel holds a tool ([0083](0083-the-side-panels-layout-dragged-and-floating.md)); a tool would be a panel inside a panel.
- **Tools for editing and "sections" for the rest:** two names for what the Tools panel shows, moves and floats alike ([0083](0083-the-side-panels-layout-dragged-and-floating.md)). "Section" stays the Tools panel's word for the block a tool is shown in.
- **Reading the sidecar's old names beside the new:** a compatibility path kept for good, for files only nightly builds wrote.
- **Keeping `apertrust:module` in the sidecar:** free, but the file would disagree with the vocabulary for good.
- **An Expert tab with direct operation access:** a second, unowned way to set parameters tools drive; operation parameters in saved edits beside tool values; ports no tool needs; darktable's whole surface back in the interface.

## Consequences

- **The docs, code, sidecar and skills use the two terms,** and the two kinds of tool: in the code, `ToolDefinition` the parent, `ProcessingDefinition` with the trait `ProcessingTool`, and `UtilityDefinition`, built, with the app's trait `UtilityTool`, planned ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)).
- **The rename lands in steps,** 4.1 to 4.7 built and 4.8 planned, the identifiers in backticks following their own step:
  - 4.1, built: a tool's settings named settings in the code, freeing the word;
  - 4.2, built: the docs say tool, the tools' pages in `docs/tools/`;
  - 4.3, built: the crate `apertrust-tools` in `crates/tools`, with the trait, its types, the session's commands and events, and the CLI's help and errors;
  - 4.4, built: the code's own names, tests and comments;
  - 4.5, built: the Fluent ids `module-…` renamed `tool-…`, in `tools.ftl`;
  - 4.6, built: the words a person sees and hears, in every language: "tool", "інструмент" in Ukrainian, "narzędzie" in Polish, including the tooltips, which say the effect in a photographer's words ([0172](0172-tooltips-in-photographers-words-never-naming-darktable.md));
  - 4.7, built: the sidecar's `apertrust:tool` and `apertrust:toolVersion` in place of `apertrust:module` and `apertrust:moduleVersion`, and version 1's `apertrust:tools` in place of `apertrust:modules` ([0048](0048-the-apxmp-format.md));
  - 4.8: the agent kit's skills, agents and commands.
- **The sidecar keeps no reading of the old names.** Only nightly builds have written them, never a release, so a file a nightly wrote before step 4.7 opens view-only, its field unknown, until Discard History… clears its edit ([0078](0078-undo-redo-and-the-edits-history.md)). That cost is accepted while Apertrust is in early development. The file's version stays 2: with no reading of the old names, no version needs to tell them apart, and a nightly from before step 4.7 opens a newer file view-only the same way, its field unknown to it.
- **What people and files hold keeps its meaning.** Tool ids keep their meaning, and from the first release their names ([0028](0028-tools-bound-to-operations.md), [0136](0136-ids-follow-the-interfaces-english-words.md)); `settings.toml`'s keys are unchanged, a tool's settings already under `tools.<id>.<setting>`; the CLI's flags are unchanged, `--set` and `--reset` taking a tool id and a control; a message id the sidecar stores is never renamed.
- **The `tools/` scripts folder, the `tool-bindings` skill and `ToolButton` keep their names.** The skill already means the tools of this decision; the others are a folder and a toolbar's button.
- An edit stores tool values, and the bindings derive operation parameters from them.
- `--param` and `Command::Set` reach only a parameter no tool owns yet, of an operation an unedited photo runs; an owned or fixed parameter is refused (`EditError::Owned`, `EditError::Fixed`).
