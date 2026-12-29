# 0160. Documents open with In short, the reference under Details

## Context

The design documents grew as the areas were built: [gui.md](../gui.md) is over 6,000 lines, [engine.md](../engine.md) 3,000, and most of the others hundreds. Each is a complete reference, written for an agent that searches it, and a person who wants to contribute to an area cannot read it in one sitting. Their sentences are long, chaining clause after clause of facts, which slows every reader.

## Decision

**An area document in `docs/` and a tool page in `docs/tools/`, over about 1,500 words, has two parts:**

- **`## In short`,** first: what someone needs to contribute to the area, readable in about five minutes, at most about 1,500 words. It says what the area does, the rules a change must keep, how it is put together, where its code lives, what is built and planned, and how to check a change. It is enough to work from, not a summary of the second part.
- **`## Details`:** the full reference, every fact, number and measurement, for an agent or for a person with one question, its sections one level down, its open questions last.

The second part is complete on its own; the first may repeat it in fewer words. No heading of the first part repeats one of the second, so every existing link into a document still lands where it did. A change to an area keeps both parts true.

**Every document is written in plain language.** The reference is ISO 24495-1:2023, Plain language, Part 1: Governing principles and guidelines. It defines plain language as wording, structure and design so clear that readers can easily find what they need, understand it and use it. Its four principles, relevant, findable, understandable and usable, are the reference for every writing rule here. Its sentences are plain: one idea a sentence, a run of facts in a list or a table, no AI tells such as staged contrasts, one-line closers, forced triads or em dashes. A document puts its point first, its headings say what each section holds, a thing keeps one word, and a verb names who acts. [standards/writing.md](../../standards/writing.md) holds the rules in full.

**Fixed shapes keep their shape:** decision records, port specs, the standards, the indexes and generated documents have no two parts, and follow the plain-sentence rules.

## Options considered

- **One long reference per area, as before:** complete, but no person reads it to start contributing.
- **A short summary on top:** a summary leaves the work to the reference; the first part must be enough to work from.
- **The short part in a file of its own:** two files drift apart, and a link to the area would have to choose one.
- **Rewriting the references short:** the details are what an agent and a reviewer need, and cutting them loses decisions' consequences and measurements.
- **Plain-sentence rules of our own, with no standard behind them:** they would cover sentences alone; ISO 24495-1 also covers what readers need, how they find it and whether they can use it, and gives every rule one reference to answer to.

## Consequences

- Every area document and tool page over the bar gains its `## In short`, and its existing sections move under `## Details`, one level down; their links keep working.
- The prose is checked with the humanizer skill, keeping every fact, and the longest chained sentences are split.
- AGENTS.md's documents rule and `.coderabbit.yaml`'s instructions for `docs/` say so; review checks a change keeps both parts true.
- `standards/writing.md` cites ISO 24495-1:2023 as the reference for plain language, and AGENTS.md's documents rule names it.
