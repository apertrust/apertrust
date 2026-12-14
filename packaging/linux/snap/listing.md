# The snap's store page

What the Snap Store's page for `apertrust` shows, at [snapcraft.io/apertrust](https://snapcraft.io/apertrust), and where each part is kept. Ubuntu's App Center shows the same page. It is listed in search once a revision is in `stable`.

## From the recipe

The store updates these from `snapcraft.yaml` at each release to `stable`, so they are changed here, never on the page:

| Field | Source |
| --- | --- |
| Title | `title` in `snapcraft.yaml`: Apertrust |
| Summary and description | The AppStream metadata, `packaging/linux/org.apertrust.Apertrust.metainfo.xml`, through `adopt-info` |
| Icon | Apertrust's 256-pixel icon, `crates/app/assets/icons/png/linux/hicolor/256x256/apps/org.apertrust.Apertrust.png`, set on the store's page: the snap's own `snap/gui/icon.png`, which `tools/package.sh` copies from there, is Apertrust Nightly's in an edge build |
| Licence, website, contact, issues, source code | `snapcraft.yaml` |

The text and links as they stand:

| Field | Value |
| --- | --- |
| Summary | A free, non-destructive, cross-platform raw photo editor |
| Website | https://apertrust.org |
| Contact | https://github.com/apertrust/apertrust/issues |
| Issues | https://github.com/apertrust/apertrust/issues |
| Source code | https://github.com/apertrust/apertrust |
| Donations | None |

## Entered on the page

snapcraft cannot set these, so they are entered on the page's Listing tab by hand, as this section gives them, and changed here first:

| Field | Value |
| --- | --- |
| Category | Photo & Video |
| Second category | Art & Design |
| Video | None yet |
| Images | None yet: up to five screenshots, in `listing/`, at the first `stable` release |
| Featured banner | None yet: `listing/banner.png`, 1920 by 640 |

## Screenshots

Each screenshot is a PNG of at most 2 MB in `listing/`, named by its place, `1-edit.png` to `5-….png`, and listed here with what it shows. A photo in a screenshot is one Apertrust may publish, such as its sample photos.

| File | Shows |
| --- | --- |
| — | — |
