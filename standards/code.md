# Code

How Apertrust's code is organised, where new code goes, and the boundaries it keeps. The reasons are in decisions [0119](../docs/decisions/0119-code-organised-by-concept-for-people-to-read.md) (code a person can read), [0065](../docs/decisions/0065-names-and-crates.md) (names and crates) and [0058](../docs/decisions/0058-a-native-engine-every-client-through-the-session-protocol.md) (the session protocol).

## Code a person can read

Code is read by people first: organise it so a reviewer, a contributor or the maintainer a year on can follow it (decision 119).

- **One concept, one module.** A concept with a decision, a type family or a feature of its own gets its module:
  - in the engine, `session/<concept>.rs` with its own `impl Engine` (`session.rs` keeps `Engine`, `Open` and the turn);
  - in the app, a module beside `main.rs` (which keeps `App`, `Shell`'s fields and the frame);
  - in the tools crate, a utility in `utility/<tool>.rs` and a processing tool in `processing/<tool>.rs`, the root holding shared code only.

  A module grown past one concept is split along its concepts. A brief names the module a new concept goes in.
- **Tests beside what they test:** `foo/tests.rs`, or `foo/tests/<topic>.rs` once large; an inline `mod tests` up to about 300 lines. A fixture other modules use lives in the crate's `testing` module; no test reaches into another module's `tests`.
- **Classifying matches are exhaustive:** a match deciding how each variant of `Command`, `Intent`, `Output` or `Event` is treated lists every variant, or-patterns where several share an answer, never `_ =>`, and holds no `#[cfg]` arm, with which clippy skips the match. Clippy's `wildcard_enum_match_arm` is denied on the function: built for the engine's classifiers of `Command`, the tests' own commands one `Command::Test` whose `TestCommand` is empty outside the tests; planned for the engine's of `Event` and the app's.
- **One place per rule:** a predicate, routing decision or helper written a second time becomes one function before a third copy, in its module, a shared module of its crate, or the lowest crate that may hold it.
- **Size prompts a look, never a cut.** Split where something splits naturally into concepts; keep one concept whole where it needs more.
  - A file over about 2,000 lines of code (tests and comments apart), a function over about 150 or a struct over about 30 fields carries its reason: a function `#[expect(clippy::too_many_lines, reason = "…")]`, a file or struct a line in `.github/code-size.toml`.
  - `tools/check-code-size.py`, in pre-commit, checks them, and also fails an entry no longer needed.
  - A declaration of data, a table or a definition, is a reason of its own; generated code is not counted.
  - A pull request adding more than about 300 lines of code to `crates/app/src/main.rs` or `crates/engine/src/session.rs` says why.
- **A move is its own commit,** changing nothing but the imports, visibility and module paths the move needs, so `git diff --color-moved` shows it whole.

## Platform code

Code for one platform, behind `#[cfg(target_os = …)]`, `cfg(windows)`, `cfg(unix)` or `cfg!(…)`, lives in three places only (decision 164):

- **`apertrust-display`,** with `apertrust-gpu-memory`, for the window and the native interface;
- **`apertrust-base`'s `platform` module** for the operating system's services: files, folders, volumes, processes, revealing a file;
- **the app's `platform` module** for the app's own choices: where its windows go, the update installer, the package kind, the menus' wiring, the second start's channel to the running instance.

Every other crate calls the base's functions. Within a `platform` module:

- **One file per platform,** `macos.rs`, `windows.rs`, `linux.rs` and `android.rs`, and one per family for what several share, named for what they have in common: `unix.rs`, `apple.rs`, `linux_kernel.rs` (Linux and Android), `desktop.rs`, or the part's name. A platform's file re-exports its families'. The module's root holds the only cfg lines.
- **The same functions on every platform,** so callers have no cfg. A platform with nothing to do does nothing, or says it can't ([Unsupported is never success](#unsupported-is-never-success)).
- **Thin:** only what the operating system decides. The logic around it stays in shared code, which every platform's tests run.
- **Tests that expect different things per platform** go in the module's tests, one file per platform, never as a cfg line in a shared test.

`#[cfg(test)]`, `cfg(debug_assertions)`, feature cfgs, `build.rs`, the binaries' entry points (`android_main`, the app's `windows_subsystem` attribute) and an attribute that only sets a lint (`cfg_attr(…, allow(…))` or `expect`) are outside the rule. `tools/check-platform-paths.sh`, in pre-commit, fails on a platform cfg anywhere else.

## Lints

- **Fix the code a lint reports;** do not silence it with `#[allow]` or an edit to the lint configuration in `Cargo.toml` or `clippy.toml`.
- **Where a lint must yield,** `#[expect(lint, reason = "…")]` says why, on the narrowest item, as a long function's `clippy::too_many_lines` does; an `#[expect]` fails once its lint no longer fires, so it never outlives its reason.
- **The FFI crates' `#![allow(unsafe_code)]`** is the one crate-wide opt-out ([`unsafe`](#unsafe)). The `#[allow]`s already in the code are changed only when a task works on their code.

## Unsupported is never success

Behaviour that is not supported, partial or a placeholder is never presented as success. The person is told, in the app (a disabled control with its reason in a tooltip, or a problem as a warning button), in the CLI (an error, a non-zero exit status) and in MCP results (an error, never an empty success). A command the session cannot carry out answers with its error, never silently.

The one exception is an install file an operation ships that is missing or isn't the build's, said in a note (decision 171). The operation renders without what needs the file, the CLI prints the note as a warning and exits 0, and MCP results carry it, as darktable-cli renders a photo without lensfun's database. Any other unsupported, partial or placeholder behaviour stays an error in the CLI and MCP.

## The engine and the UI

- **The engine never depends on UI code.** Every client (the desktop UI, the web UI, MCP, scripts) reaches it through the session protocol ([docs/session-protocol.md](../docs/session-protocol.md)).
- **Widgets only emit commands;** they never touch engine state.

## `unsafe`

- `unsafe` is denied workspace-wide. Only FFI crates may opt out, with `#![allow(unsafe_code)]` at the crate root: `apertrust-display` and `apertrust-gpu-memory`.
- The one exception is the app crate's `android_main`, exported `#[unsafe(no_mangle)]` under `#[expect(unsafe_code, reason = …)]`, since android-activity finds the entry only by its unmangled name; there is no other unsafe in the app (decision 122).

## Crates

The crates and their roles are listed in [docs/crates.md](../docs/crates.md), with each one's state, built and planned.

- **Each crate lives in `crates/<name>`,** its package name without `apertrust-`: the app in `crates/app`, operation crates in `crates/op/<id>` (decision 65).
- **A crate is added when its first real code lands,** and only when a module of an existing crate cannot do: `unsafe` FFI, a dependency direction that would otherwise break, or a decided boundary such as an operation's (decision 65). Keep the number of crates small.
- **A new crate goes into `members`** in the root `Cargo.toml`, and its rule, the workspace crates it may depend on, into `[workspace.metadata.crate-deps]` there, which `tools/check-crate-deps.py` checks in CI and pre-commit.
- **Shared dependency versions** live in the root `Cargo.toml` under `[workspace.dependencies]`.

## Data files

Data files live in the top-level `data/`, as darktable's (decision 45): darktable's verbatim under their names, those several crates or readers outside Rust read, the settings schema first, and the built-in themes.

- Each is added with its first consumer, its provenance in `data/README.md`.
- It is embedded at build time by the one crate that parses it, never read from an installed folder. The one exception is Lensfun's database, shipped as files beside the program for its licence and checked against hashes the binary holds (decision 165).
- Icons, fonts and locales stay in `apertrust-ui`, kernels in their operation crates.
