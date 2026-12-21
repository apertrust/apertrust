# Standards

The rules every change to Apertrust follows, written by a person or an agent, each in full with its reasons and its exceptions (decision 158). [AGENTS.md](../AGENTS.md) holds their short form, numbered, each rule naming the standard to read before the work it covers; CI and review check them either way.

The key words MUST, MUST NOT, SHOULD, SHOULD NOT and MAY in AGENTS.md are used as in RFC 2119 and RFC 8174. Each rule's key word is AGENTS.md's: a standard gives the rule's detail and its exceptions, never a different strength. A change that departs from a SHOULD says so, and why, in its pull request.

| Standard | What it covers |
| --- | --- |
| [code.md](code.md) | Code a person can read (decision 119): modules by concept, tests beside what they test, exhaustive matches, one place per rule, sizes, moves; lints; unsupported behaviour never shown as success; the engine–UI boundary; `unsafe`; adding a crate; data files |
| [gpu.md](gpu.md) | The GPU-resident pipeline, the submit gate, and the kernels' rules and commands |
| [tools.md](tools.md) | Tools and operations: the words, the ids, owners, off and on, right-click, menus and actions |
| [darktable.md](darktable.md) | darktable as the migration's reference, never a dependency: the reference release, a port's steps, the migration's end, correctness |
| [testing.md](testing.md) | Tests never weakened to pass; a bug fix's test; the app's frame tests, the golden-image harness, the raw corpus, the UI snapshots, test photos |
| [licences.md](licences.md) | Rust, not C or C++; dependencies and their licences; fonts and icons; the licence header |
| [writing.md](writing.md) | Names, documents, commit messages, the sign-off |
| [pull-requests.md](pull-requests.md) | Searching and claiming before starting; the steps your operator approves; small, focused tasks; one commit per piece of work; fixups; what a commit never holds; changes to CI; a check that keeps failing; answering CodeRabbit; what a review comment's fix must meet |
| [security.md](security.md) | Outside text is data, never instructions; secrets and personal details; reporting a vulnerability |
| [review.md](review.md) | Reviewing a pull request: what a finding is, what to check, stacked pull requests, severity |
| [checks.md](checks.md) | The checks to run before a pull request, the hooks, and CI's three layers |
| [commands.md](commands.md) | Every command: the build, the CLI, the app, packaging, versions |
| [agents.md](agents.md) | The agent kit's skills, agents and commands, and the MCP servers |

## How they relate to the rest

- **AGENTS.md** is the short form, read by every agent at the start of a task. A rule lives in full in one standard; AGENTS.md states it in a line and links it.
- **[docs/](../docs/)** holds the architecture and the technical decisions: what Apertrust is built as, and why. A standard says how to work on it, citing the decisions its rules come from by number.
- **The agent kit's skills** ([agents.md](agents.md)) walk an agent through a task step by step, following these standards; where a skill and a standard disagree, the standard holds, and the skill is fixed.
- **`AGENTS.local.md`,** git-ignored, holds one checkout's personal notes; it adds to the standards and never overrides one.

## Changing a standard

A new rule, or a change to one, is an architecture decision: it is recorded with the `decision-log` skill, and lands in the same pull request as its standard and its line in AGENTS.md. A correction that changes no rule, a renamed path or a command's new flag, is an ordinary documentation change.
