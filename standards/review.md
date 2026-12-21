# Review

For anyone reviewing a pull request here, Codex and CodeRabbit included. Review against AGENTS.md's rules and the standards they link; flag what breaks them, with the file and line.

## What a finding is

What [the fix bar](pull-requests.md#what-a-review-comments-fix-must-meet) would fix, and a break of the rules:

- a bug a person hits in ordinary use, with the steps that hit it;
- a security hole with a real way in;
- a document, doc comment or code comment that says something the code does not do, or names an item that has moved or been renamed;
- code beyond the pull request's scope, or code that breaks a rule a standard states, as **What to check** lists.

Leave out what needs no person's input to reach: several input events of different widgets within one frame, two runs of a script at once, a value or schema no declaration uses, an unusual file system, a test fixture's input no test passes. Where a fix would need a new code path or a feature, say so in one line as a follow-up, not as a finding. Leave style rustfmt and clippy already hold to them.

## What to check

- **Scope.** The pull request does what its issue asks and no more: one control, one command or one feature. Code beyond that is a finding.
- **Where the code goes** (decision 119; [code.md](code.md)). New code sits in the module of its concept; a concept of its own gets its module. Tests sit beside what they test, a fixture other modules share in the crate's `testing`. A match classifying `Command`, `Intent`, `Output` or `Event` lists every variant, with no `_ =>` and no `#[cfg]` arm. A rule, predicate or helper written a second time becomes one function. A file, function or struct past its size has its reason, and a moved one's reason still holds.
- **Moves.** A commit that moves code changes nothing but the imports, visibility and module paths the move needs: read it with `git diff --color-moved`; any other line that is not moved is a finding.
- **Tests** (decision 120; [testing.md](testing.md)). An app frame test drives the real frame through the benches; a test that copies a frame step, or makes an `App` of its own, is a finding. A rule that depends on time passing is tested on the part that owns it, not the frame. A test checks what its name says: name the change to the code it would miss.
- **The engine–UI boundary, the GPU and kernel rules, and the tools' rules** ([code.md](code.md#the-engine-and-the-ui), [gpu.md](gpu.md), [tools.md](tools.md)), as written.
- **Docs follow the code.** Every place in `docs/`, `standards/`, AGENTS.md, doc comments and code-size reasons that names what the pull request changes, moves or renames says what is now true; documents say what is decided and built, with no earlier designs.
- **Commits.** Each builds on its own and is signed off (`git commit -s`); no commit only fixes review.

## Stacked pull requests

A pull request whose description starts "**Stacked on #N**" holds the commits of the ones below it. Review its own commits, those after its base's head; a finding in a lower one belongs to that pull request's review.

## Severity

- **P0 or P1** for a bug a person hits or a security hole;
- **P2** for a broken rule or a wrong document;
- **P3** for the rest that still meets the bar.
