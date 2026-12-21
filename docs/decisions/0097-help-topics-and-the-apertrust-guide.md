# 0097. Help topics and the Apertrust Guide

## Context

Apertrust needs help a person can reach from where they are: every tool, and the other places that need explaining, such as the Browser, the Tools panel and Settings. The help is a website of its own, built in its own repository, versioned with the app's releases and translated into the interface's languages. The app must link into it without breaking when its pages move, and old releases must keep working. In darktable, the help links each widget to a page path held in a table compiled into darktable (`src/common/usermanual_url.c`). The manual's languages are in a list compiled in too. So a page that moves breaks the link in every release already shipped.

## Decision

**The Apertrust Guide.** The help is a website called the Apertrust Guide, at `guide.apertrust.org`, built from the repository `apertrust/apertrust-guide`. In the app, every item that opens it says Help; the Help menu's item says Apertrust Guide. Help always opens a reference page, the one for the place it is in; the reference page leads on to the how-to's and concepts (Content, below).

**Topics are the Guide's page paths.** The app knows only topics, and a topic is the path of the page in the Guide that answers it: `tools/processing/exposure`, `browser`, `settings/storage`. A topic, once in a release, is never renamed or removed. When a page moves, merges or splits, the Guide keeps its old path and answers it with a redirect to the page that now answers it (The Guide's repository, below). So the app needs no change, and every release already shipped still lands.

- **A tool's topic** comes from its kind ([0093](0093-one-tool-model-processing-tools-and-utility-tools.md)) and its id, with nothing declared: `tools/processing/<id>` for a processing tool, as `tools/processing/exposure`; `tools/utility/<id>` for a utility tool, as `tools/utility/export`, `tools/utility/history` and `tools/utility/collections`. Built, but for `ToolDefinition::help: Option<&'static str>`, which will override it where a tool's help is elsewhere, which should be rare (planned).
- **Every other place offering help names its topic:** `browser`, `viewer`, `toolbar`, `tools-panel` (the Tools panel, its name and its action's id), `import` (the Import sheet), `settings/<page>` for each page of Settings, `dialogs/<id>` for a dialog with a Help button. The Guide's start page needs none.
- **Learn's links** each name the topic of the page they open, compiled in: the tutorial's, `getting-started/first-edit`; the how-to's, as `how-to/fix-a-colour-cast`; `the-window` and the places' own, `tools/utility/export`'s among them; and the concepts', as `concepts/processing-order`.

**The URL.** The app joins four parts and opens the system's browser, through `xdg-open` on Linux and the BSDs, which follows the browser's desktop entry where egui's does not, and egui's `open_url` (eframe's `links`, already built in) elsewhere: `{base}/{version}/{language}/{topic}/` for a topic, for example `https://guide.apertrust.org/1.0/uk/tools/processing/exposure/`, answered by the page at that path, and `{base}/{version}/{language}/` for the Guide's start page, `https://guide.apertrust.org/1.0/uk/`.

- **`base`** is the setting `help.url`, `https://guide.apertrust.org` by default, so a person can point it at a mirror or a copy of their own (built). It is hidden: on no page of Settings, changed only in `settings.toml`.
- **`version`** is the release's major and minor, `1.0`, for a build whose version is exactly a release's `X.Y.Z`, an alpha's or a beta's stage apart (`0.1.0a` gives `0.1`; decision 44's versions); `development` for every other, a commit after a tag and a version git cannot read among them.
- **`language`** is the interface's: `uk`, `pl`, and `en` for both British and American English, the Guide written in British English as the interface's source is; the pseudo-locale takes `en`.
- The app holds only the topics it opens, Learn's among them, never a list of the Guide's pages or languages.

**Asking first.** The first time a person chooses Help, the app asks whether to open the Apertrust Guide online, naming the address. Open opens it and keeps that address in the setting `help.allowed`, which the app keeps by itself, so Help opens it at once from then on; a new `help.url` asks again. Declined, nothing opens and nothing is kept: the next Help asks again, so the question is also where the Guide's address is said (built). Where the platform shows no alert, Help runs only where it would not ask, `help.allowed` being `help.url`, its items drawn disabled otherwise, saying why, as Discard History's are; it never opens without asking (built).

**Where Help is** (built but for a dialog and the `help` action on the Browser, planned; Settings' button in its footer, and on the Mac, whose Settings window has no footer, at the bottom start of its page):

| Place | How | Topic |
| --- | --- | --- |
| A tool's ⋯ in the Tools panel | Help, its last item, after the layout's, a line before it: the registry action `section-help`, acting on its own section as the `section-*` items do | `tools/processing/<id>` or `tools/utility/<id>`, or its override |
| The Help menu | Apertrust Guide, its first item after macOS's search: the action `guide` | None: the start page, `{base}/{version}/{language}/` |
| The browser bar's options menu | Help, last | `browser` |
| The Tools panel's ⋮ | Help, last | `tools-panel` |
| The Toolbar's right-click menu, the toolbar menu | Help, last, after Customise Toolbar…, a line before it | `toolbar` |
| Settings, and a dialog that needs explaining | A Help button, an icon at the footer's start, on the Mac's Settings at the bottom start of its page, "Help" its tooltip and its name for screen readers | `settings/<page>`, `dialogs/<id>` |
| Learn's panel, from its Toolbar button ([gui.md](../gui.md#learn)) | A link, its page's | Its own: the tutorial's, a how-to's, a place's or a concept's; its footer's Apertrust Guide the start page |
| What has the focus | The action `help`, no key by default: F1 to F5 are the colour labels, as darktable has them ([the default keyboard map](../gui.md#the-default-keyboard-map)), so a person binds one | Its own topic, a Tools panel tool's header its tool's, `tools/processing/<id>` or `tools/utility/<id>` or its override, as its ⋯'s Help; an Import sheet tool's header none, as its ⋯ |

The Viewer has no Help item of its own, and the Browser's is the browser bar's options' Help, which its own right-click menu repeats; the `help` action gives `viewer` or `browser` while one has the focus. The photo's and a thumbnail's right-click menus hold no Help: they act on photos, and decision 91 bounds them to 16 items. The Import sheet's Help is a button at its footer's start, as Settings' is, opening the topic `import` ([0086](0086-import-in-a-window-of-the-dialog-host.md)); its Import tool's ⋯ holds no Help.

**In the code** (built but for `Dialog(id)` and the action `help` on the Viewer and the Browser, planned), one way to name a page and one to open it, which every place, Learn and a later control's Help reuse:

- **`Topic`,** in `apertrust-tools` (`help.rs`), with no egui and no app types, so the CLI and the MCP server can name pages too. It is a page's path: lowercase ASCII, digits, `-`, `_` and `/`, with no `#` and no slash at either end (built). `ProcessingDefinition::topic` and `UtilityDefinition::topic` give a tool's topic from its kind and id, and `help::tool` gives it by its id (built). `ToolDefinition::help` overrides it (planned).
- **`Place`,** in the app's `help` module: one variant for each place offering Help that is not a tool (`Browser`, `Viewer`, `Toolbar`, `ToolsPanel`, `Import`, `Settings(page)`), its topic from an exhaustive match, so a new place has one before it builds; `every_topic` lists every Tools panel tool's, every place's and every one of Learn's links' (the app's `learn` module), for the test and `--list-help-topics` (built). `Dialog(id)` comes with the first dialog that has a Help button (planned).
- **`Guide`,** the URL from `help.url`, the build's version and the interface's locale, a function of them alone, tested on its own. The version is `X.Y` only where the version is exactly a release's `X.Y.Z`, before the first release tag `development` too, and for `0.0.0`, the version of a build git could not tell.
- **`Intent::Help(Option<Topic>)`** asks the app for a page (`Ask::Help`). `None` is the start page, sent by Help › Apertrust Guide and by the footer's Apertrust Guide in Learn's panel. Every other place's Help sends its topic, as a tool's ⋯ Help and a link of Learn's panel do. The `help` module handles it: it asks first, then opens the URL through `Platform::open_url`. On the desktop that is `xdg-open` on Linux and the BSDs and egui's `open_url` elsewhere. The tests' platform records the URL, so a frame test checks the URL a click opened ([0120](0120-tests-drive-the-apps-real-frame.md)).
- **The pieces a place uses:**
  - `HelpButton` in `apertrust-ui` for a footer, and `Learn` for Learn's panel, the Import sheet's first.
  - One helper adding Help to a menu after a line (`menus::add_help`).
  - The registry's `section-help`, `guide` and `help`: a place's menu runs `help` on its place.

**The Guide's repository** (built, but its checks against the app):

- **Astro with Starlight,** Astro's own theme for documentation, builds it, as Astro builds apertrust.org, and GitHub Pages serves it. Starlight brings what the Guide needs: languages with an English fallback, a search that runs in the browser (Pagefind), dark and light, and accessible navigation. A page's path is where readers find it, and it is the page's own topic. A tool page is the exception: it sits at its title, `tools/processing/white-balance`, and claims the tool's id, `tools/processing/white_balance`, its label in snake_case (decision 136). The page's front matter lists the other topics it answers, its own path being implied (`topics: [tools/exposure]` on `tools/processing/exposure`, had it moved from there). An entry may name a heading on the page after a `#`: `tools-panel/hidden-tools#hidden-tools` sends the topic `tools-panel/hidden-tools` to the page's Hidden tools heading, a heading whose id the page fixes so that it is the same in every translation. The `#` is the front matter's alone; a topic never holds one, so the app's URL never carries a fragment, and the redirect adds the heading.
- **A topic other than a page's own path becomes a redirect page** at that path, `/{version}/{language}/{topic}/`, to the page that claims it. The redirects are generated from the pages' `topics` as the site is built. A page that moved keeps its old path, and a topic for a heading lands on it. A path the site does not have reaches the site's 404 page, a topic no page claims among them. GitHub Pages serves that page for every such path. For any path under a version and a language, it says the page is not written yet in that version and language, with the search and a link to the start page. A page not translated is the English page with Starlight's line saying so. A language the Guide does not have reaches English through the same 404 page, so the app's URL always lands.
- **Versions are branches:** `main` builds `/development/`; a `release-X.Y` branch, cut at the release of X.Y.0 and kept for its patch releases, builds `/X.Y/`, which shows the Guide of the newest X.Y release; `/latest/` redirects to the newest. One workflow builds every branch with its own base path into one site; every minor release's Guide stays published, its redirects its own.
- **Its structure,** the pages by kind and path, the sidebar and each kind's template, is the repository's `docs/structure.md`.
- **Translations** (planned) go through Weblate with po4a, as darktable's manual does, once the English pages settle: a changed English paragraph marks its translations for review instead of leaving them stale.

**Checks in both directions** (the app's built, the Guide's planned):

- In the app, a test holds every tool and every place that offers Help to a topic; places may share one.
- `apertrust --list-help-topics` prints every topic the app uses, one a line, and opens no window, as `--list-adapters` does.
- The Guide's CI builds the app at `main`, and a release branch at its release's tag, and runs that build. It fails on:
  - a topic no English page claims, by its own path or its front matter;
  - a topic two pages claim;
  - a topic in a page's front matter that is another page's own path.

**Content.** The Guide is for people editing photos. It follows [Diátaxis](https://diataxis.fr/)'s four kinds, each page one kind:

- **Getting started,** Diátaxis's tutorial: one walk from opening a raw to exporting it.
- **How-to's,** named by what a person wants, not by a tool: "Fix a colour cast", "Recover blown highlights", "Straighten the horizon", "Export for the web"; a few numbered steps with pictures, each linking the tools it uses.
- **Reference,** where Help lands. It holds:
  - A page per tool, the same on every one: what it is for in a line, when to reach for it, links to the how-to's that use it, then each control and what it does. An intro to both kinds of tools at `tools` comes before them.
  - A page per place: the Browser, the Viewer, the Toolbar, the Tools panel and the Import sheet.
  - A page per page of Settings.
- **Concepts,** Diátaxis's explanation, short and optional, linked from the reference: the two kinds of tools, scene-referred editing, why the processing order is fixed.

## Options considered

- **Page paths in the app with nothing to keep them,** as darktable's table: every page that moves breaks the releases already shipped, and the app would need a release to fix a link.
- **A `/topic/` namespace of redirects,** `{base}/{version}/{language}/topic/{topic}/`, every topic a redirect page apart from the pages. The `topic/` part reads as noise in an address people see and share. Topics that are the pages' own paths stay just as stable through the redirects the Guide generates when a page moves.
- **A table of topics to pages in the app,** shipped with each release: the same breakage a step removed; the Guide changes more often than the app.
- **darktable's help mode,** a Toolbar button turning the pointer into a question mark for the next click. It is a button and a mode of its own, out of reach of the keyboard. ⋯'s item, the menus and the `help` action reach the same pages.
- **F1 for help:** F1 to F5 are darktable's colour-label keys, which Apertrust keeps.
- **Hugo,** as darktable's manual: a second site toolchain beside apertrust.org's Astro, for what Starlight already does.
- **starlight-versions,** a Starlight plugin keeping old versions as copies in `main`: still in early development by its own account, and a release's Guide is better built from that release's branch, as the app is from its tag.
- **mdBook,** in Rust: its translations are weak, and the rule of Rust first (decision 5) covers what ships with the app, not the website's tools.
- **Docusaurus,** with versions and translations built in: a React toolchain beside apertrust.org's Astro.
- **"Manual" and `manual.apertrust.org`:** a manual reads as the technical reference the Guide is not. **`help.apertrust.org`:** the site's own name is the Guide, and help.* is where people look for support, which Apertrust may want for that later.
- **Only the latest release's manual online,** as darktable's: a release's Help would land on a newer Guide's pages, describing controls it does not have.
- **A reference alone,** a page per tool listing its controls, as darktable's manual is: it answers what a control does, not how to get the photo a person wants, which the how-to's do.
- **Help opening a how-to** where a tool has one obvious task: Help asks what this is, which only reference answers; the how-to is a link down the page.
- **`workspaces` for the Tools panel:** the panel is named Tools, and its page holds more than workspaces.
- **A tool page at its id,** `tools/processing/white_balance`: an address people see and share reads as the page's title, hyphenated as every other page's, while the id stays the topic it claims.
- **`help.url` as a row of Settings:** almost nobody changes it, and a wrong address breaks Help only once the browser opens.
- **Opening the browser without asking:** Help is the person's own choice, but it is the app's first reach to the Internet from the desktop, so it asks once.
- **Keeping a No,** Help then only saying where the Guide is: a person who declined once would have no way back to the Guide from the app.

## Consequences

- `apertrust-tools`: `Topic` and a tool's topic from its kind and id (built); `ToolDefinition::help` (planned).
- `apertrust-ui`: `HelpButton` and `Learn`, its panel (built).
- The app: the `help` module, `Guide`, `Intent::Help` and asking first; `Platform::open_url`; the action `guide` in the Help menu; the hidden settings `help.url` and `help.allowed`; the action `section-help`, Help in a tool's ⋯; their messages in every language (built). `Place`, `every_topic` and `--list-help-topics`, with the test holding every tool and place to a topic (built). Help in the browser bar's options, the Tools panel's ⋮, the Toolbar's right-click menu, the Import sheet and Settings' footer on Windows and Linux (built). Learn, the Toolbar's button and the action `learn`, its panel's links compiled in, each with its words in every language (built). The action `help` for what has the focus on a Tools panel tool's header (built); on the Viewer and the Browser, and Help in the dialogs that need one (planned).
- The repository `apertrust/apertrust-guide`: Astro with Starlight, the topic redirects and the 404 page, and the versioned build with its deployment to `guide.apertrust.org` on GitHub Pages (built). Planned: the CI against the app's topics, fixed heading ids, a stub page for every topic, then the content.
- gui.md's Help menu, ⋯, the browser bar's options, the Tools panel's ⋮ and the toolbar menu list the items; the roadmap lists the work.
