# Icons

Apertrust's app icon, the Slider A: a serif A, a hairline and a heavy stem on bracketed feet under a beaked apex, whose crossbar is a slider's track running past both legs, its marker held in the counter. The track breaks round the marker, and the break is a cut, painted with nothing: whatever is behind shows through it, and it sets the marker apart without colour.

- **The drawing** is on a 64-unit grid: the apex at 6, the baseline at 58.5, the track straight from 3 to 61 with round ends beyond, reaching 1.5 and 62.5 (1 and 63 in the simplified drawing); in the logo its right end is straight to 57, reaching 58.5. At 32 px and below each icon is drawn from its `-small` SVG, the simplified drawing: a heavier hairline, plain slab feet, a thicker track and a larger marker; the edit's Windows icon at 16, 20 and 24 px each from its own SVG.
- **The colours:** the A ink #1E1A16 on light grounds and cream #F4EEE2 on dark ones; the marker #D66A20 on light, #DC7028 on dark. The single-colour files draw the marker in the A's colour, the cut keeping it apart.

## Apertrust Nightly's icon

Apertrust Nightly installs beside Apertrust, so its icon is the same Slider A, unchanged, on a night-indigo plate: it never reads as Apertrust's in the Dock, the taskbar or a launcher. Each app-icon source has a twin, `apertrust-nightly-<suffix>.svg`, the same drawing with only these colours changed, the light macOS icon taking the dark one's white rim, which holds on the indigo plate:

| | Plate | Edge | A | Marker |
| --- | --- | --- | --- | --- |
| macOS, light | #26304F | rim, white at 0.12 opacity | cream #F4EEE2 | #E8823A |
| macOS, dark | #171D33 | rim, white at 0.12 opacity | cream #F4EEE2 | #E8823A |
| Windows | #26304F | edge #3C4870 | cream #F4EEE2 | #E8823A |
| Linux | #26304F | lip #161C30 | cream #F4EEE2 | #E8823A |
| Android | background #26304F, a colour in the Gradle project | none | cream #F4EEE2 | #E8823A |

The twins are `apertrust-nightly-macos.svg`, `-macos-dark.svg`, `-macos-small.svg`, `-macos-dark-small.svg`, `-square.svg`, `-square-small.svg`, `-linux.svg`, `-linux-small.svg` and `-android-foreground.svg`. The edit's document icon, the plates, the mark and the logos have none: the edit's icon is the file type's, which Apertrust Nightly's Windows executable carries as it is and its macOS bundle draws with the same badge.

## SVG sources (`svg/`)

| File | Use |
| --- | --- |
| `apertrust-macos.svg` | macOS app icon, 1024 canvas, 824 plate centred with shadow (Apple's grid): a flat cream plate (#F4EEE2) with a hairline rim, the mark's grid 72% of the plate's width |
| `apertrust-macos-dark.svg` | The same on a dark plate (#1E1A16), the A cream, for macOS's dark icon appearance |
| `apertrust-macos-small.svg`, `apertrust-macos-dark-small.svg` | The same with the simplified drawing, for 32 px and below |
| `apertrust-plate.svg`, `apertrust-plate-dark.svg` | The plates alone, full-bleed, for design tools and the web |
| `apertrust-square.svg`, `apertrust-square-small.svg` | The Windows icon: the mark on a rounded cream plate (#FBF8F1) with an edge (#D9CDB6), so the ink A holds on a dark taskbar |
| `apertrust-apxmp-windows.svg`, `apertrust-apxmp-windows-small.svg`, `apertrust-apxmp-windows-16.svg`, `-20.svg`, `-24.svg` | The edit's (`.apxmp`) document icon on Windows, in Windows 11's style: a white page with rounded corners, a fold at the top right and a thin grey outline, the Slider A centred, no text; the `-16`, `-20` and `-24` drawings each on its size's pixel grid, the outline, the track, the feet and the marker on whole pixels. macOS draws its own page for the edit, with the word APXMP, and the badge below on it |
| `apertrust-apxmp-macos-badge.svg`, `apertrust-apxmp-macos-badge-small.svg` | The badge on the edit's document icon on macOS: the mark alone, ink and #D66A20 on a transparent square, 80 units for the mark's 61.5, centred, for the system to place at the middle of its page; the `-small` drawing at 32 px and below. One badge for Apertrust and Apertrust Nightly |
| `apertrust-linux.svg`, `apertrust-linux-small.svg` | The Linux icon: the mark on the cream plate standing on a lip of its edge colour |
| `apertrust-android-foreground.svg` | The Android adaptive icon's foreground, 108 units for its 108 dp layer: the mark at 0.8 of its grid, centred, inside the 66 dp circle every launcher's mask keeps; its background is the plate's cream, #F4EEE2, a colour in the Gradle project |
| `apertrust-mark.svg` | The mark alone, tight bounds, transparent background, ink and #D66A20: in the app, the web and docs |
| `apertrust-mark-mono.svg` | The mark in one colour, `currentColor`, with its cut: UI, favicons, monochrome print |
| `apertrust-logo.svg` | The full logo: "Apertrust" with the Slider A as its A, ink letters, for light backgrounds: the web, docs, the README |
| `apertrust-logo-dark.svg` | The same with cream letters and the #DC7028 marker, for dark backgrounds |
| `apertrust-logo-mono.svg` | The full logo in one colour, `currentColor`, the cut as in the mono mark |

The short logo is the mark, the full one the logo.

- **The logo's letters,** "pertrust", are Fraunces 600 at the optical size 144, 75 units for the 64-unit mark, from x 64 on the mark's baseline, 58.5, a unit of letter spacing taken out; the track stops at 57. They are outlined, so no font is needed to draw them.
- **Fraunces** is © The Fraunces Project Authors, under the SIL Open Font License 1.1, taken from Google Fonts' repository (`ofl/fraunces`, `Fraunces[SOFT,WONK,opsz,wght].ttf`, commit `4024282d9b0c`) and outlined with fontTools. Only the outlines are here; the font is not shipped.
- **Where it goes:** never place the icon or the mark beside the logo, where the A would repeat; leave clear space of the marker's width, 9 of the mark's 64 units, on every side; draw the logo at least 24 px tall. Smaller, the mark then the name, side by side, takes its place.

## PNG and platform files

Every file below is rendered from the SVGs by `tools/build-icons.sh` (the app's `icons` example, resvg and nothing else), each PNG at its own size; run it after an SVG changes and commit what it writes.

- `png/macos/AppIcon.iconset/`: every size macOS expects, 16 to 1024 with the @2x names, from `apertrust-macos.svg` and, at 32 px and below, `apertrust-macos-small.svg`.
- `png/macos/AppIcon-dark.iconset/`: the same for the dark appearance. An `.icns` holds one appearance only, so the dark set waits for packaging with an asset catalog.
- `apertrust.icns`: the light iconset's PNGs, as `iconutil` would pack them but without its additions.
- `png/windows/`: 16, 20, 24, 32, 40, 48, 64, 96, 128 and 256 px, from `apertrust-square.svg` and its `-small` drawing.
- `apertrust.ico`: the Windows icon, holding all the sizes above as PNGs.
- `png/macos/Assets.xcassets/EditBadge.iconset/`: the badge at 16 to 512 px with the @2x names, from `apertrust-apxmp-macos-badge.svg` and its `-small` drawing, in an asset catalog with its `Contents.json` files (written by hand, the PNGs by the script). `tools/package.sh` compiles the catalog with `actool` into the bundle's `Assets.car`, and `UTTypeIconBadgeName` in `packaging/macos/Info.plist` names the set; Apertrust Nightly's bundle names it too.
- `png/windows/apertrust-apxmp-*.png` and `apertrust-apxmp.ico`: the edit's document icon at the same sizes, from `apertrust-apxmp-windows.svg`, its `-small` drawing at 32 px and its `-16`, `-20` and `-24` drawings at those sizes.
- `android/mipmap-<density>/ic_launcher_foreground.png`: the adaptive icon's foreground at 108, 162, 216, 324 and 432 px, mdpi to xxxhdpi, from `apertrust-android-foreground.svg`, in a resource folder's layout, which the Android Gradle project adds to its resources (decision 122).
- `png/linux/hicolor/`: the freedesktop icon theme's layout, 16 to 512 px from `apertrust-linux.svg` and its `-small` drawing, and `scalable/apps/` (a copy of `apertrust-linux.svg`), each file named after the app id, `org.apertrust.Apertrust`, as the desktop file's `Icon=` names it.
- **Apertrust Nightly's** are rendered beside them, from its twins: `png/macos/AppIcon-Nightly.iconset/` and `AppIcon-Nightly-dark.iconset/`, `apertrust-nightly.icns`, `png/windows/apertrust-nightly-<size>.png` and `apertrust-nightly.ico`, in `png/linux/hicolor/` the files named `org.apertrust.Apertrust.Nightly.png` and, in `scalable/apps/`, `.svg`, and `android-nightly/mipmap-<density>/ic_launcher_foreground.png`.
- `png/mark/`: the mark alone, 256, 512 and 1024 px high, transparent.

## In the app

- **The window's icon** is compiled into the binary (`src/platform/`, `icon_png` in each platform's file):
  - on a Mac, the macOS iconset's 512 px plate, which eframe makes the Dock icon of an unbundled run;
  - on Windows, the Windows icon at 256 px;
  - elsewhere, the Linux icon at 256 px;
  - in a development build, the one that names itself Apertrust Nightly (`APERTRUST_NIGHTLY=1`, or a build past a release tag), Nightly's of the same kind.
- **Packages** use the platform files here instead ([docs/packaging.md](../../../../docs/packaging.md)): the `.icns` in the app bundle and, for the edit's badge, `Assets.car` compiled from the catalog, the `.ico` in the Windows executable and its installer, the hicolor tree on Linux, the adaptive icon's foregrounds in the Android APK; Apertrust Nightly's (`--nightly`) take Nightly's files. The Windows executable also holds `apertrust-apxmp.ico`, as its icon resource 2, which the installer names as the edit's icon (`apertrust.exe,-2`), Nightly's too.

## Metadata

The SVGs and PNGs carry no embedded metadata, and the `.icns` and `.ico` hold only those PNGs: the script writes no chunk but the image's own. Keep it that way when replacing an SVG: strip C2PA, XMP and text.
