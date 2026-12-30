# 0149. The app checks for and installs its own updates, signed

## Context

Apertrust is installed by downloading a package or running `tools/install.sh`, and nothing tells a person a newer build exists, so people stay on old nightlies (#438). An update that the app downloads and runs itself is code from the network executed on someone's computer. It needs three things the project has none of yet: network access that is not a person's click, a signing key, and an installer. Each install path is one more thing to build, test and keep working on every release. So the app installs for the two packages whose people have no other way to update, and says that an update exists for the rest. Decision [0129](0129-downloads-pinned-files-through-one-downloader-on-rustls-with-ring.md) says "nothing is fetched on its own" and gives the app one downloader (ureq 3 on rustls and ring). The principles rule out telemetry. The desktop packages are not signed today ([packaging.md](../packaging.md), What is not there). `SHA256SUMS` proves a download matches its release, not that the release is Apertrust's.

## Decision

**A check the person allows, a version list the project signs, the one downloader, and an installer for the macOS app and the Windows installer alone.**

### What a person sees

- **Asked once.** The first start asks "Check for updates automatically?" with Check Automatically and Don't Check; the answer is the setting `updates.check` (Settings › General, "Check for updates automatically", a switch). Nothing is checked before the answer. A Snap, and Android from a store, which the store updates, have no question, no setting and no check.
- **Check for Updates…** checks now, whatever the setting. It sits in the app menu after About Apertrust on macOS and in Help before About Apertrust elsewhere, as an action `check-for-updates`. A small dialog answers with one of three things:
  - The version, "Apertrust Nightly 0.0.0+400 is available. You have 0.0.0+392.", with a link to its notes. On the macOS app and the Windows installer it also has **Update and Restart**. On the other packages it says how to get the update (below). Every kind has **Later**, which hides the Toolbar's button (below).
  - "… is the latest version."
  - Why it could not check.
- **An update waiting is a button in the Toolbar,** not a notice over the photo. A notice fades after a few seconds and sits over the photo being judged. An update is not urgent, so it waits where it is seen. The button shows at the Toolbar's right end, after the last item, only while an update waits. It is fixed and no item of the Toolbar's list (decision [0092](0092-the-toolbar.md)), and it folds into » last. Unlike the Toolbar's other buttons, which have no border, it has a rounded border in the accent colour. It carries Lucide's `circle-arrow-down` and the label **Update**, also in the accent colour and shown whatever Toolbar labels is. Its tooltip shows the small logo, the version installed, the version available and a link to the release notes (`docs/gui.md`, The Toolbar). A click opens the dialog Check for Updates… does. **Later** hides the button until the next start or a newer version. While it shows, the menu's Check for Updates… reads **Update Available…** and opens the same dialog.
- **Every automatic check** that finds a version only shows that button, never a dialog. The app never restarts by itself; every edit is saved before it restarts.
- **Each package updates as its owner allows;** only the first two install:

| Package | Update |
| --- | --- |
| macOS `.app` | Downloads, checks, replaces the app, restarts |
| Windows installer | Downloads, checks, runs the installer, restarts |
| Windows portable zip | Says an update is available, with the download page |
| Linux AppImage | Says an update is available, with the download page |
| Linux `.deb`, `.rpm` | Says an update is available; the package manager installs it |
| Linux tarball | Says an update is available, with `tools/install.sh` |
| Android APK | Says an update is available, with the download page |
| Snap, and Android from a store | Nothing: no question, no setting, no check; the store updates it |

- **Where the person cannot write the install,** the dialog falls back to the download page, as the other packages do. That is a macOS `.app` in an `/Applications` another user owns, or a per-machine Windows install that needs elevation and cannot run quietly. More packages may install themselves later, if people ask.

### What is sent

**One request for the channel's version list and one for its signature, nothing else.** The two files are assets of the same release, fetched whole and compared on the computer, so the requests carry no identifier and no usage. They carry only what any request carries: the address it comes from and the User-Agent `Apertrust/<version>` that base's downloader sets on every request (`Downloader::new`). The running version is the one thing it says. GitHub, which serves the files, sees that. Nothing about the computer, the photos or the settings is sent, and the check never runs from the CLI or a batch job.

### The version list and its signature

- **`update.toml` and `update.toml.minisig`,** assets of the channel's release: Apertrust's latest release for Apertrust, the `nightly` release for Apertrust Nightly. It is TOML, as the settings, the state and the workspaces are, and the signature is over its bytes. It holds:
  - the version (decision [0044](0044-logging-the-banner-and-versions.md)'s, compared by the same order)
  - a link to the release's notes
  - the download page as a field of its own, `https://apertrust.org/download/`, which picks the package for the person's system and explains how to open an unsigned one
  - for each package kind and architecture, its URL, size and SHA-256, as decision 0129's registry names a pinned file

  The nightly and release workflows write it, then sign its exact bytes.

  The app fetches it from a fixed URL, never the GitHub API, whose rate limits a check would meet:

  - Nightly: `https://github.com/apertrust/apertrust/releases/download/nightly/update.toml`
  - Releases: `https://github.com/apertrust/apertrust/releases/latest/download/update.toml`, which GitHub redirects to the latest release's asset with no API call.
- **The signature is minisign's,** post-quantum SLH-DSA-SHA2-128s, minisign 2's default (`minisign -G`, never `-E`, which makes Ed25519). A key made so never needs replacing for quantum computers. It costs about 10 KB a list, and a pinned minisign 2 in the signing step, since older versions sign Ed25519 alone. It is verified against a public key built into the app. **Each channel has a key pair of its own:** the nightly private key is a secret of the `nightly` environment alone, the release's of the release's alone, each given to its signing step alone, as the snap token is. The nightly workflow runs on every push to `main`, so a leak there must not sign an update that release people install: Apertrust Nightly trusts the nightly public keys only, Apertrust the release keys only. Each channel's app holds its list of public keys, so a key can be replaced by shipping its successor first.
- **A list is used only if its signature verifies,** and only if its version is newer than the running one: a list that names an older version offers nothing. That does not stop every replay: with build 392 installed, a replayed signed list for 393 still verifies after 400 is published, and offers 393, never a build older than the installed one. The list carries no expiry, which would need a clock the check does not trust, so a stale list is not detected.
- **A package is downloaded by base's downloader,** its URL, size and SHA-256 taken from the verified list: one HTTP stack, one set of timeouts and retries, a job with progress and Cancel. A file whose size or hash differs is refused and deleted, as decision 0129 says.
- **The libraries:** `minisign-verify` 0.3 (MIT, no dependencies, one author's single-purpose crate, 0.3.2 of 2026-12-10), and the downloader already built. Nothing else is added.

### Decision 0129's rule

"Nothing is fetched on its own" gains one exception: the version list, and only while `updates.check` is on. It is fetched once at each start and then no more than once a day while the app runs. A person's Check for Updates… needs no setting. A package is still downloaded only after a click on Update and Restart.

### The code

- **`apertrust-base`'s `update` module,** behind a feature, as `download` is: fetch the list, verify it, compare versions, pick the package of this install. Pure and tested on fixtures, a bad signature, an older version and a missing package among them.
- **The app** holds the setting, the question, the menu item, the Toolbar button, the dialog and two installers, one per package kind that installs, in its platform code; they are small (replace a bundle, run an installer).
- **How an install knows its kind:** the package writes it at build time (`tools/package.sh`), never guessed at run time from the folder it runs in.

## Options considered

- **`cargo-packager-updater`** (0.2.3, Apache-2.0 OR MIT, last release 2025-07-21, from the repository of the packaging tool already in use, active in December 2026): it does the check, the minisign verification and the install of `app`, `appimage`, `nsis` and `wix` formats. It is not chosen. It brings its own HTTP client, reqwest, beside decision 0129's ureq. So the app would carry two HTTP stacks and two sets of rules for what is fetched, and a crate whose releases lag the repository. It knows no Snap, zip or Linux package, which the app must say something about anyway. Its install code is the part worth reading when ours is written. Its signature format is the same minisign, so the choice can be revisited without changing the signing.
- **A version list from the GitHub API** (releases/latest): no file for the workflows to sign, but then nothing to verify, and rate limits for people behind shared addresses.
- **Sparkle and WinSparkle:** C or Objective-C libraries, which decision 5 refuses unless no Rust option exists.
- **Checking by default, with no question:** a request the person never allowed, against the principle that nothing leaves the computer unasked.
- **An in-app install for every package:** the AppImage, the portable zip and the rest each need their own installer, tested on every release, for people who have a package manager, a store or a download page already. Only the macOS app and the Windows installer, whose people have no other way, install; the button and Check for Updates… are built first and stand alone if the installers wait.
- **A notice over the photo, not a button:** it fades after a few seconds and covers the photo being judged, for something that is not urgent.
- **One signing key for both channels:** one leaked secret would sign for release people.
- **Ed25519 keys** (`minisign -G -E`): 64-byte signatures, but a quantum computer could one day forge with such a key, which would then have to be replaced by shipping its successor first. The list is fetched at most once a day, so SLH-DSA's size costs nothing a person notices.

## Consequences

- **Built so far:**
  - `apertrust-base`'s `update`.
  - Check for Updates… with its dialog, in the app menu or Help. The alert says what the check found and how to get it, and has Later.
  - The automatic check, timed by `update::schedule::Schedule`, and the Toolbar's Update button, with the menu item's Update Available… label.
  - Each channel's public keys, which the app holds in `data/update-keys.toml`. They are made and rotated with `tools/update-key.sh` ([packaging.md](../packaging.md), Update keys).
  - The nightly workflow, which writes, signs and publishes Apertrust Nightly's `update.toml` with the `nightly` environment's secret key.
  - The release workflow, which writes and signs each release's `update.toml` with the `release` environment's secret key and drafts it with the release. That environment deploys from release tags alone, which only maintainers may push.
  - Update and Restart with the macOS app's installer: the package downloaded by the session's job `DownloadUpdate`, checked, swapped in for the bundle beside it, and opened by a helper once the app has quit through Quit's path. Where the bundle cannot be replaced, the alert offers the download page and says why ([packaging.md](../packaging.md#the-macos-apps-updates)).
  - Update and Restart with the Windows installer: the installer downloaded by the same job, then run passive by a helper once the app has quit through Quit's path, and the app opened again. Where this user cannot write the install's folder, as a per-machine install's, the alert offers the download page and says why ([packaging.md](../packaging.md#the-windows-installers-updates)).
- **The keys are the maintainer's:**
  - each channel's secret key is its environment's `UPDATE_SIGNING_KEY`, backed up offline;
  - a key is replaced by shipping its successor first;
  - `tools/update-key.sh` does all of this ([packaging.md](../packaging.md), Update keys).
- **Docs to follow with the steps:** gui.md (the menus, the question, the Toolbar button, the dialog), settings.md and the schema (`updates.check`), packaging.md (the list, the signatures, the key, the package kind), and the README's Installation.
- **Decision 0129** is edited to name the one exception. A package file is checked, through the SHA-256 the signed list names. What stays missing is the operating systems' code signing of the packages (Apple's, Windows'), which the signature here does not replace.
