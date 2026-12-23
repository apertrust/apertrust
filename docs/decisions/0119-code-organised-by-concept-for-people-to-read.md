# 0119. Code organised by concept, for people to read

## Context

Crates and their boundaries hold ([0065](0065-names-and-crates.md)), but inside the biggest files concepts gathered where the code already was. On main, eight files hold over 2,000 lines of code each, tests and comments apart, `crates/app/src/main.rs` over 9,000 of them and `crates/engine/src/session.rs` nearly 6,000; 72 functions run over 150 lines; `Shell` has 124 fields. Tests sit inline in the biggest files and in `foo/tests.rs` in the newer ones. A new session command touches about 14 places, and some of them end in `_ =>`, so a forgotten one fails silently. The code is read by people first: a reviewer, a contributor, the maintainer a year on.

## Decision

Code is organised so a person can read and understand it: one concept to a module, tests beside what they test, every rule written once, classifiers that the compiler holds complete. Six rules, with the checks that hold them:

1. **One concept, one module.** A concept is something with a decision, a type family or a feature of its own. Where it lives:

   - In the engine: `session/<concept>.rs`, with its own `impl Engine`. `session.rs` keeps `Engine`, `Open` and the turn.
   - In the app: a module beside `main.rs`. `main.rs` keeps `App`, `Shell`'s fields and the frame.
   - In the tools crate: a utility in `utility/<tool>.rs` and a processing tool in `processing/<tool>.rs`. The crate's root holds shared code only.

   A module that has grown past one concept is split along its concepts. A brief to an agent names the module a new concept goes in. Held by review.
2. **Tests beside what they test.** A module's tests in `foo/tests.rs`, or `foo/tests/<topic>.rs` once large; an inline `mod tests` up to about 300 lines. A fixture other modules use lives in the crate's `testing` module, and no test reaches into another module's `tests`. Held by `tools/check-code-size.py` for the inline tests, and by review.
3. **Classifying matches are exhaustive.** A match that decides how each variant of `Command`, `Intent`, `Output` or `Event` is treated lists every variant, with or-patterns where several share an answer, never `_ =>`. A new variant then fails to compile until every place has decided it. Such a match holds no `#[cfg]` arm, because clippy skips a match that has one. Held by clippy's `wildcard_enum_match_arm`, denied on each such function. It is built for the engine's classifiers of `Command`, and planned for its matches on `Event` and the app's.
4. **One place per rule.** A predicate, a routing decision or a helper written a second time becomes one function before a third copy. The function goes in its module, in a shared module of its crate (`format`, `testing`), or in the lowest crate that may hold it. Held by review; SonarQube Cloud flags duplication on new code.
5. **Code a person can read.** Where something splits naturally into concepts, it is split. Where one concept needs more, it stays together, and a split never cuts a concept in two to meet a number. These are prompts to look again, not limits: a file over about 2,000 lines of code, a function over about 150, a struct over about 30 fields. Each one past them carries its reason.

   - A function carries an `#[expect(clippy::too_many_lines, reason = "…")]` (clippy's `too_many_lines` at 150, a workspace lint).
   - A file or a struct carries a line in `.github/code-size.toml`. `tools/check-code-size.py` checks it and fails an entry that no longer needs one, so the list only shrinks.

   A declaration of data, a table or a definition, is a reason of its own; generated code is not counted. A pull request adding more than about 300 lines of code to `main.rs` or `session.rs` says why.
6. **A move is its own commit.** A commit that moves or renames code changes nothing but the imports, visibility and module paths the move needs. `git diff --color-moved` then shows it whole. Refactoring and behaviour go in commits of their own. Held by review.

## Options considered

- **Hard size limits that fail CI:** they would cut concepts in two to meet a number, the opposite of readable code.
- **Review alone:** the rules held only as well as each review remembers them; the files grew under review.
- **Warnings without reasons:** CI builds with `-D warnings`, so a warning fails anyway, and one silenced without a reason says nothing to the next reader.
- **A source-size tool such as tokei in CI:** a dependency for one count the script makes in a few lines.

## Consequences

- [standards/code.md](../../standards/code.md) states the six rules, and AGENTS.md in short; the agent kit's reviewer checklist, developer brief and `desktop-architecture` skill follow.
- `tools/check-code-size.py` runs in pre-commit and so in CI; `.github/code-size.toml` starts with every file, struct and inline test module over its prompt today, each with its reason, and each step of the reorganisation removes its own entries.
- `too_many_lines` is a workspace lint at 150 lines; the functions over it carry their reasons.
- Where code for one platform goes is [0164](0164-platform-code-only-in-platform-modules.md)'s.
- Rule 3's lint is denied on the engine's classifiers of `Command`, which are made exhaustive. The tests' own commands are one `Command::Test`, whose payload has no value outside the tests, so no arm needs a `#[cfg]`. The engine's matches on `Event` and the app's follow.
