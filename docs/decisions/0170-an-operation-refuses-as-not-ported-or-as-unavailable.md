# 0170. An operation refuses as not ported or as unavailable

## Context

`apertrust_plugin::NotPorted { operation, what }` says "{operation}: {what} is not ported yet" ([0021](0021-the-operation-interface.md)). For an operation that is ported but lacks what the install should give it, a file it ships or a model it downloads, that message is false. AGENTS.md rule 20 asks that what cannot run be said as an error, under its real cause, in every client.

The refusal reaches clients as `SessionError::Plan(PlanError::NotPorted(…))`, which the session protocol carries as JSON (decision 108), the CLI prints and the MCP server returns as its text. An addition to the protocol keeps every existing variant's shape, and raises no version (decision 43's rule: versions rise for a removal or a change an older reader would misread, never for an addition).

## Decision

**`prepare` returns `PrepareError`,** an enum in `apertrust-plugin` (`crates/plugin/src/operation.rs`, beside `NotPorted`) with one variant for each cause:

```rust
pub enum PrepareError {
    /// A setting combination the port does not cover yet.
    NotPorted(NotPorted),
    /// Ported, but this install lacks what it needs to run.
    Unavailable(Unavailable),
}

/// What an operation needs and this install lacks: a file it ships missing or not
/// the build's, or a platform that does not provide it.
#[error("{operation}: {what} cannot run: {why}")]
pub struct Unavailable {
    pub operation: Id, // read through apertrust_base::wire::id
    pub what: Id,      // read through apertrust_base::wire::id
    pub why: String,
}
```

- `PrepareError` derives `Debug`, `Clone`, `PartialEq`, `Eq` and `thiserror::Error`, each variant `#[error(transparent)]` and `#[from]`, so `?` on a helper that returns `NotPorted` still works in `prepare`. It derives no serde: it never crosses the protocol itself. `NotPorted` stays as it is, `Copy`, with its message unchanged. `Unavailable` derives serde as `NotPorted` does, and is not `Copy`.
- `apertrust_plugin` re-exports both from `src/lib.rs`.
- `Operation::prepare(&self, params, image, input) -> Result<Prepared, PrepareError>`. Every operation keeps its own helpers returning `NotPorted`; only the signatures of `prepare` and what a `prepare` body returns directly change.

**The engine:** `PlanError` gains `Unavailable(#[from] Unavailable)`, `#[error(transparent)]`, beside `NotPorted`, which stays for the planner's own refusals (the downscale's). `impl From<PrepareError> for PlanError` maps each variant to its own, by a match naming both with no wildcard, so the planner's two calls of `prepare` (`pipeline/builder.rs` and `pipeline/readouts.rs`) keep their `?`. On the wire it is `{"type":"Unavailable","data":{"operation":"lens","what":"the Lensfun method","why":"…"}}` inside `SessionError::Plan`, an addition; `NotPorted`'s JSON is unchanged.

**The message** names the cause. An operation that needs a downloaded model would say "{operation}: {what} cannot run: its model is not downloaded". The Lensfun method refused so without lensfun's database, "lens: the Lensfun method cannot run: lensfun's database is unavailable: cannot read its file slr-nikon.xml in …: No such file or directory (os error 2)", until decision 171 replaced the refusal with a note of the same text after the method's name (built).

**What each client shows:**

- **The CLI** prints the error's text and exits with an error, as it does for any plan error; no CLI code changes.
- **The MCP server** returns the text as the render's failure, as it does for any plan error; no MCP code changes.
- **The app** logs the plan error under `pipe`.

**Who uses `Unavailable`:** an operation whose processing is ported but cannot make its render at all without something of the install that is missing or not the build's, as an operation reading a downloaded model would. A setting combination the port does not cover stays `NotPorted`. An operation that can still render without it, leaving its correction out, renders and says so in a note instead (decision 171): Lens correction's Lensfun method, without lensfun's database, renders as darktable's empty database does (built). No shipped operation refuses as `Unavailable` now; the variant, `PlanError::Unavailable` and their wire shape stay for one that cannot render at all.

**Rule 13** holds as it is: `PlanError` and `PrepareError` are not among the protocol's classified enums, and the match in `From<PrepareError>` names every variant. `SessionError` keeps its variants, so its index in the round-trip test does not change; the test gains a sample of `SessionError::Plan(PlanError::Unavailable(…))`.

## Options considered

- **A reason field on `NotPorted`** (`reason: NotPorted | Unavailable`): the type's name would still say "not ported" for a ported method, every one of its constructions across the operations would gain a field, and its JSON shape would change rather than grow.
- **A second trait method,** `Operation::available(params, image) -> Result<(), Unavailable>` with a default, which the planner calls before `prepare`: a smaller change, but two calls hold one truth. `prepare` would still need an answer for the missing database, `NotPorted` again, which the golden harness and every direct caller of `prepare` would see, and every caller would have to remember the check.
- **Rewording `NotPorted`'s `what`** for the database: its message would still end "is not ported yet".

## Consequences

- `apertrust-plugin`: `PrepareError` and `Unavailable` in `operation.rs`, re-exported, with tests of both messages, `NotPorted`'s unchanged (built).
- Every `impl Operation` changes its `prepare`'s signature, the operation crates, the golden harness's and the engine's test operations among them; a `prepare` body that returns `Err(NotPorted { … })` directly writes `.into()`. The compiler lists each.
- `apertrust-engine`: `PlanError::Unavailable` and `From<PrepareError>` in `pipeline/plan.rs`; a planner test with an operation refusing as unavailable; the protocol test's sample (built).
- `apertrust-op-lens`: `lensfun::prepare` and `prepare_with` return `PrepareError`. They refused as unavailable without the database, each of the four `lensfun::Unavailable` causes with its text in `why` and no "not ported" in the message, until decision 171 replaced that refusal with an uncorrected render and a note (built).
- [docs/plugins.md](../plugins.md#the-interface), [docs/engine.md](../engine.md#limits-and-errors), [docs/session-protocol.md](../session-protocol.md#where-it-lives) and [docs/ports/lens-lensfun.md](../ports/lens-lensfun.md#the-database) describe the refusal. The `port-module` skill's setup step names `Unavailable` beside `NotPorted`, a pull request to the agent kit once this lands.
