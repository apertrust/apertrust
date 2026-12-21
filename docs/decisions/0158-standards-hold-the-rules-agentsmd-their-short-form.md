# 0158. Standards hold the rules, AGENTS.md their short form

## Context

AGENTS.md held every rule in full, with the commands, the crate table, the CI layers and the review guidelines. That was about 350 dense lines. Every agent reads them at the start of every task, and most are about work the task is not doing. A rule had no place of its own to link to, and its reasons and exceptions made the file longer for every reader.

## Decision

**The rules live in full in `standards/`,** a top-level folder of one document per area: `code.md`, `gpu.md`, `tools.md`, `darktable.md`, `testing.md`, `licences.md`, `writing.md`, `pull-requests.md`, `security.md`, `review.md`, `checks.md`, `commands.md` and `agents.md`, indexed by `standards/README.md`. Each holds its rules with their exceptions and commands, citing the decisions they come from by number.

**AGENTS.md is their short form.** It holds four parts:

- a few lines on what Apertrust is
- numbered rules, one line each, with RFC 2119's key words (MUST, SHOULD, MAY), each naming the standard to read before the work it covers
- the review guidelines in short, under their own heading, which Codex reads
- `## This repository`: the phase, the crates' layout in a paragraph, the main checks, and the paths and conventions

A change that departs from a SHOULD says so, and why, in its pull request.

**`docs/` holds the architecture and the technical decisions:** what Apertrust is built as and why. The standards say how to work on it. The crate table, each crate's role, moves to [crates.md](../crates.md), beside each crate's state.

**One place per rule:** a rule is stated in full in one standard. AGENTS.md states it in a line and links it; a skill follows it, and where the two disagree the standard holds and the skill is fixed. A new rule, or a change to one, is a decision, recorded with its standard and its line in AGENTS.md in the same pull request.

## Options considered

- **AGENTS.md holding every rule in full:** every agent reads every rule on every task, and a rule's reasons crowd out the rules.
- **The standards in `docs/`:** `docs/` is the architecture's; the rules for working on the code are a different kind of document, read at a different time.
- **The standards in a repository of their own,** shared between projects: Apertrust is one project, and its rules change with its code.
- **The rules only in the agent kit's skills:** the kit is optional, and a contributor without it would have no rules to follow.

## Consequences

- AGENTS.md shrinks to its short form; CONTRIBUTING.md, the design docs, the decision records and code comments that cited an AGENTS.md section cite its standard.
- `.coderabbit.yaml` gives CodeRabbit the standards as code guidelines beside AGENTS.md.
- `.github/docs-only-paths.txt` and pre-commit's `docs-only` match `standards/`, so a change to the standards alone skips the code's checks.
- The agent kit's skills and agents that cite AGENTS.md's sections cite the standards, through a pull request to the kit.
