# Agents

The tools that help an AI-assisted contributor follow the standards. AI-assisted work follows the same rules as any other, the contributor accountable for every line ([AI_POLICY.md](../AI_POLICY.md); decision 67).

## The agent kit

The skills, agents and commands live in the agent kit, [apertrust/agent-kit](https://github.com/apertrust/agent-kit), version 0.4.0 for this checkout.

- **It is optional:** a Claude Code plugin, or its `install.sh` into the git-ignored `.claude/`, `.agents/` or `.codex/agents/`; Codex skills and command workflows install under `.agents/skills/`.
- **The rules are in the standards,** checked by CI and review either way. A skill follows them; where the two disagree, the standard holds and the skill is fixed by a pull request to the kit.
- **The hooks stay in this repository** ([checks.md](checks.md#the-hooks)).

## Skills

With the kit installed, follow a skill when its task comes up; without it, the standard each names holds the same rules:

| Skill | Its task |
| --- | --- |
| `port-module` | A darktable port, from the spec to the golden and gradient checks ([darktable.md](darktable.md)) |
| `golden-tests` | The harness and the raw corpus: cases, ΔE results, tolerances, when a baseline may change ([testing.md](testing.md)) |
| `slang-kernels` | Kernels: the interface, fp32 and uniform rules, differentiability, Slang's derivative traps ([gpu.md](gpu.md)) |
| `desktop-architecture` | Crates, the engine–UI boundary, threads, GPU resources, egui, platform code, errors, profiling, packaging ([code.md](code.md)) |
| `decision-log` | Recording a decision so the record, the index, the design docs, the standards, AGENTS.md and the skills agree |
| `new-plugin` | Engine plugins: an operation crate with its manifest, schema, kernel and tests |
| `tool-bindings` | Tool bindings, invariants and transfer functions ([tools.md](tools.md)) |
| `ui-conventions` | The UI's look and behaviour |

## Agents

- **`product-manager`** orchestrates, run as the main session (`claude --agent product-manager`): it keeps the roadmap and the Planka board (where: `AGENTS.local.md`), plans the work, runs the other agents and brings decisions to the maintainer on the board.
- **`architect`** weighs options and records decisions, never writing code.
- **`developer`, `porter`** (one darktable module, spec to passing checks), **`reviewer`** (read-only), **`tester`** (runs checks, never fixes) and **`ux-designer`** (never code) take whole tasks.
- **Several porters or developers** run at once in separate worktrees.
- **Each gets one deliverable** ([pull-requests.md](pull-requests.md#small-focused-tasks)).

## Commands

- `/port <module>`: a porter in its own worktree, then the reviewer.
- `/golden [case...]`: the ΔE, timing and gradient checks against the port specs' results.
- `/draft-commit` and `/draft-pr`: written to the git-ignored `PR.md`; opens the PR only when asked.
- Every skill is also a command of its own name.

## MCP servers

- **DeepWiki's public MCP server,** which the kit adds (its README says how), answers questions about darktable, wgpu, Slang, egui and rawler. It indexes their current branches, so it is for orientation only: a port reads darktable's source at the reference release's tag ([darktable.md](darktable.md#the-reference-release)).
- **Apertrust's own MCP server** is `apertrust-mcp`, built so far as `--headless`, a session of its own (decision 108; [commands.md](commands.md#the-cli)).
