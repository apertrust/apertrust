# 0129. Downloads: pinned files through one downloader, on rustls with ring

## Context

Apertrust has no network code. Two needs bring it: the sample photos, a set Help › Get Sample Photos… downloads from `github.com/apertrust/apertrust-sample-photos` and opens, and later the models of decisions [0011](0011-a-differentiable-pipeline-and-matching-a-reference-photo.md) and [0060](0060-ai-inference-with-onnx-runtime.md), the acceleration packs, and possibly lens data. Each must arrive as the file the build expects, and HTTPS needs TLS, which [0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md) keeps to Rust where it can.

Prior art: greycard, another raw editor in Rust, downloads its models with ureq 3, rustls on ring, webpki-roots and sha2. It has:
- a registry of pinned files (a URL fixed to a commit, the size, the SHA-256, the licence);
- resumable `.part` files named with the hash's first 12 characters;
- retries with backoff on 5xx, 408, 429 and timeouts;
- connect and read timeouts;
- then the hash checked and the file renamed into place.

## Decision

**Nothing is fetched on its own.** A download starts only on a person's click, or later on a feature's first use, after the app has said what it fetches, how big it is and, for a model, its licence; Welcome's Download and Open, whose row says what it fetches, names no size, which only the release's lookup knows ([0155](0155-a-first-start-assistant-in-the-start-window.md)). Help's pages open in the browser ([0097](0097-help-topics-and-the-apertrust-guide.md)), not through the downloader. The one exception is the app's version list for updates, fetched on its own only while `updates.check` is on ([0149](0149-the-app-checks-for-and-installs-its-own-updates-signed.md)).

**Every download is a checked file:** its URL fixed (a release's asset or a commit, never "latest" or a branch), and its size in bytes and its SHA-256 known before it starts. They are pinned in the build for a model and published with the release for the sample photos (below). A file whose size or hash differs is refused and deleted. The one exception besides the version list is an update package. The signed version list names its URL, size and SHA-256 instead of the build ([0149](0149-the-app-checks-for-and-installs-its-own-updates-signed.md)). The check is the same, and the pin comes from a list whose signature verified.

**One downloader for every download** (built): `apertrust-base`'s `download` module, behind a `download` feature as base's other parts are, so only the crates that download build its libraries. Base is the lowest crate the app, the CLI and the AI code all reach, so there is no new crate ([0065](0065-names-and-crates.md)). For each file:

- it runs as a background job ([0057](0057-jobs-as-darktables-control-jobs.md)) with its progress and Cancel;
- it writes a partial file beside its destination, named with the first 12 hex digits of its SHA-256 and ending `.part`. It resumes it with a range request where the server allows one, else starts again. A partial file of the same destination under another SHA-256, a file published again since, is removed first;
- connect and read timeouts; retries with backoff on 5xx, 408, 429 and timeouts, never on another 4xx;
- the size checked as the bytes arrive, the SHA-256 at the end, then a rename into place through `apertrust_base::fs`, [0043](0043-settings-and-apertrusts-folders.md)'s safe write where a file is replaced.

**The libraries** (built):

| Crate | Licence | Role |
| --- | --- | --- |
| `ureq` 3 | MIT OR Apache-2.0 | Blocking HTTP, no async runtime, on the job's thread; default features off, `rustls-no-provider` and `rustls-webpki-roots` on, since its default `rustls` brings aws-lc-rs |
| `rustls` 0.23 | Apache-2.0 OR ISC OR MIT | TLS; default features off, `ring` on; its cryptography provider set in one place, base's |
| `ring` 0.17 | Apache-2.0 AND ISC | rustls's cryptography provider; compiles C and assembly from BoringSSL |
| `webpki-roots` 1 | CDLA-Permissive-2.0 | The trusted certificates, Mozilla's list (MPL-2.0), built into the binary: the same on every platform, nothing more on Android; updated with each release |
| `sha2` | MIT OR Apache-2.0 | The SHA-256 |
| `zip` 9 | MIT | The sample photos' zip: default features off and `deflate-flate2` alone, over the `flate2` already in the tree on its backend in Rust, miniz_oxide, since its defaults bring bzip2 and zstd, C libraries |

**Two approvals, the maintainer's:**

- **ring is an exception to [0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md)**, recorded there as ONNX Runtime's is. It is reversible: rustls takes its provider as a setting, so graviola, a provider in pure Rust, could replace ring in that one place. rustls marks ring's provider deprecated, since 0.23.48, for its lack of post-quantum key exchange. So TLS agrees on a classical one. That is enough here, since what is fetched is public and its integrity is the SHA-256 it is checked against, not TLS's.
- **webpki-roots' licence, CDLA-Permissive-2.0, is allowed in `deny.toml`**; the change lands with the code.

**The sample photos, the first user:** `apertrust-library`'s `samples` module, `samples.release` and the item, all built.

- **The build names one release** of the sample repository by its number `N` alone, tagged `photos-N`. The number is raised when a set no longer suits the builds naming the last one. A release can be published again under its number, with its edits changed or a photo added, while every build naming it reads its sidecars. Its zip is `https://github.com/apertrust/apertrust-sample-photos/releases/download/photos-N/Apertrust-Sample-Photos-N.zip`.
- **The release says how to check it:** beside the zip, the release's `SHA256SUMS`, in `sha256sum`'s format, holds its SHA-256, and a `HEAD` on the zip's URL gives its size. Both are read from the release's own downloads, never GitHub's API, once the item is chosen and before it asks, and the download is checked against them.
- **`samples.release`,** a hidden setting with no Settings row, as `help.url`, is unset by default, which is the build's number. Set to another, the app gets that release the same way, so a new set can be tried before a commit names it.
- **Unpacking:** into a temporary folder beside the destination, with a zip that has an entry whose path leaves that folder refused. The folder is then renamed to Apertrust Sample Photos in the platform's Pictures folder and opened in folder mode, unless a folder or a photo has opened since the download started, which stays. Where that folder is already there, the item looks the release up as for a first get, then asks, naming the download's size: Open Folder, Get Again or Cancel.
  - Open Folder opens it and downloads nothing.
  - Get Again closes a sample photo open, saving its edit, then downloads the set again. It moves each of its files over the file of the same path in the folder and leaves every other file there. So the edits made to the sample photos are replaced and a file the person added stays.
- **The item,** Help › Get Sample Photos…, looks the release up, then asks, with the zip's size and the destination: Get Photos and Cancel. Where the release can't be looked up, offline say, the alert says why instead, with nothing asked. The download is a background job with its progress and Cancel; a failure is an alert with its reason ([0041](0041-dialogs-as-native-modal-windows.md)). The first-start assistant's Download and Open ([0155](0155-a-first-start-assistant-in-the-start-window.md)) runs it through the same module with no question, the person's click being the answer, and tells a failure on its own page.

**Models** (planned): a registry in the code, as greycard's, each model's files pinned with their URL (to a commit), size and SHA-256, its licence and source shown before the download and written beside the files. They go in a models folder of their own, kept until the person removes them, never the disk cache, which evicts ([0076](0076-the-cache-kinds-limits-and-control.md)). The acceleration packs of [0060](0060-ai-inference-with-onnx-runtime.md) are pinned files through the same downloader.

## Options considered

- **rustls with aws-lc-rs,** ureq's and rustls's default: a large C library built with CMake.
- **rustls with graviola:** pure Rust and no exception, but younger, x86-64 and arm64 only, and on x86-64 only processors with AES-NI, AVX2 and BMI2; kept as the way out of ring's exception.
- **native-tls:** the system's OpenSSL on Linux, and none on Android, so a vendored OpenSSL compiled in.
- **The platform's HTTP through FFI:** none on Linux, and a lot of FFI on the others.
- **`rustls-platform-verifier`** for the system's certificates: on Android it needs a Java and Kotlin part, more than [0122](0122-apertrust-on-android.md)'s one forwarding class.
- **reqwest:** an async runtime for a few downloads on a job's thread.
- **A download in the browser:** the app could not check, unpack or open it.
- **The sample zip's size and SHA-256 pinned in the build:** every release published again under its number would be refused by every build naming it.
- **The digest from GitHub's API:** a second service with its own rate limit, for what the release's own `SHA256SUMS` says.
- **An approximate size in the build for the alert, or none:** the first a number to keep up, the second an alert that no longer says how much it downloads.

## Consequences

- [0005](0005-rust-and-no-c-or-c-unless-no-rust-option-exists.md), [standards/licences.md](../../standards/licences.md) and [dependencies.md](../dependencies.md) name ring's exception; `deny.toml` allows CDLA-Permissive-2.0 with the code, and `CREDITS.md` lists the new crates.
- [crates.md](../crates.md) describes base's `download`, the library's `samples` and the item; [library.md](../library.md), [gui.md](../gui.md#help) and [settings.md](../settings.md) describe the sample photos, the item and `samples.release`; [ai.md](../ai.md#models) and [0060](0060-ai-inference-with-onnx-runtime.md) say where models and packs come from.
- The downloader's tests and `samples`' run against a local HTTP server in the test, never the Internet. The cases are a resumed partial file, a wrong size and a wrong hash refused, a retry after 503, a cancel and a zip entry leaving its folder.
- ring builds its C with the target's compiler and C headers. Measured on the M4, `cargo check` of rustls with ring for `x86_64-pc-windows-msvc` and `x86_64-unknown-linux-gnu` fails at `assert.h` without the target's headers. So `tools/clippy.sh --all`, CI's clippy for Windows and macOS from the Linux runner ([0070](0070-ci-in-three-layers.md)), gives ring's build script a stand-in C compiler that writes empty objects, for another platform than the machine's. Clippy never links, so what it checks is unchanged, and the target's headers (Apple's SDK is licensed for Apple's hardware alone) are never needed. Windows on Arm's build needs clang, ring's own requirement.
- Open: whether the map's online tiles ([0037](0037-one-view-the-photos-tab.md), on `native-tls`) and the server's TLS ([0071](0071-a-self-hosted-server-with-sync.md), a provider in Rust) move to this stack, one TLS stack for Apertrust; until decided, they stay as their records say.
