# 0130. Pointers: the system's shapes first, Apertrust's art where none fits

## Context

A **pointer** is the image that follows the mouse; a **cursor** is Apertrust's mode, chosen in the Toolbar's well, that decides what a press on the photo does ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)). A cursor, a widget or a drag asks for a pointer.

What is built asks egui for its system shapes from a dozen places, and has four faults:

- **Panning has no hands on Windows:** Windows has no open or closed hand, and winit maps egui's `Grab`, `Grabbing` and `Move` all to `IDC_SIZEALL`, the four-arrow move pointer.
- **The picker's badge trails the pointer:** the overlay draws it beside the system crosshair ([0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md)'s 104.7), and the hardware pointer moves ahead of the frame.
- **The badge is sized in the interface's points,** not the system pointer's, so it follows Interface size rather than the pointer size a person chose.
- **GNOME's Adwaita crosshair covers the pixel being picked:** its 2-pixel bar sits on the hotspot.

egui can show a custom pointer, `CustomCursorImage`, a bitmap with no scale. winit turns it into an `NSImage` sized in points equal to the bitmap's pixels on the Mac. So a 1x bitmap is soft on a Retina display and a 2x one twice too large. On Linux the system does not scale a custom pointer to the person's pointer size, so Apertrust must. Windows enlarges one by the pointer size itself, and macOS does so by Pointer size.

It is product scope darktable does not cover ([0002](0002-rewrite-darktable-first-then-apertrusts-own-way.md)), which shows its own arrow while a picker is on.

## Decision

**Every pointer is asked for by its meaning, through one API, `apertrust_ui::pointer`.** Where the platform has a system shape with that meaning, the system draws it, at the person's size and in their colours. Where it has none, Apertrust draws its own art, sized and painted from the system's own pointer. Nothing else in the code sets a pointer. The design in full, with the inventory of every pointer, its tests and its open questions, is [gui.md, Pointers](../gui.md#pointers). Built so far:
- the API with the system's shapes, every call site on it, the gate and `interface.system_pointers`;
- the panning hands on Windows, the first art;
- the system pointer's read;
- the pickers' own icons as their pointers, a pipette whose hotspot is just past its tip, and the precise crosshair for an area being drawn, on the Mac through its route, the overlay's badge their fallback sized from the system pointer;
- the Geometry cursors' icons as their pointers, drawn the same way.

The 240 fps check of AppKit's resets is still to do by hand. The steps are 130.1 to 130.3, each a pull request, and 130.4 the upstream proposal ([roadmap.md](../roadmap.md#pointers)).

### One `Pointer` per meaning

`Pointer` is an enum of meanings, each naming its system fallback, an `egui::CursorIcon`. A variant comes with the first feature that needs it:

| `Pointer` | Fallback | Comes with |
| --- | --- | --- |
| `Arrow`, `Text`, `Move`, `NotAllowed`, `NoDrop` | `Default`, `Text`, `Move`, `NotAllowed`, `NoDrop` | The API, 130.2 |
| `Resize(Resize)`: a column, a row, vertical, each edge and corner | Its `Resize*` | The API, 130.2 |
| `Hand { closed }` | `Grab`, `Grabbing` | The API, 130.2; art on Windows |
| `Precise { badge: Option<Badge> }` | `Crosshair` | The API, 130.2; art with 130.3 |
| `Cursor(Icon)`, a Geometry cursor's own icon as the whole pointer | `Default` | Orientation's turns and Freehand rotation |
| `Picker(Icon)`, a picker's own icon, a pipette, as the whole pointer | `Crosshair` | The pickers, 130.3 |
| `Cell` | `Cell` | Rotate and Perspective's structure lines |
| `Badged(Badge)`, the arrow with a badge | By its badge: `Default` for apply, `Copy` for copy, `NotAllowed` for cannot | Copy and apply (Phase 3) |
| `Brush`, `Pen`, `Target` | `Crosshair` | Masks and retouch (Phase 4) |
| `Hidden` | `None` | The first overlay that draws its own mark at the hotspot: Colour Calibration's checker nodes, the tone equalizer |
| `Link` | `PointingHand` | The first real link |

`NoDrop` says a release here places nothing, as the Toolbar's customise drag off the Toolbar; `NotAllowed` says a press here cannot act.

### Three sources, and the line between the pointer and the overlay

- **The sources,** chosen behind the API, never by the caller: the system's shape; Apertrust's art; or hidden, the overlay drawing an equivalent mark at the hotspot in the same frame.
- **The pointer** is small, static and tied to the hotspot, at most 1.5 times the system pointer's box, its badge included, and must not lag.
- **The overlay** keeps whatever scales with the photo, is larger than the pointer or must be clipped to the photo: areas, handles, labels, a brush's circles, gradient lines.

### The art

- **One set of shapes in two layers,** an outline and a fill, painted in the palette read from the system's own arrow (its fill, its outline, and on Windows whether it has a shadow). Else the platform's default applies: a black fill and a white outline on macOS and Linux, a white fill and a black outline on Windows. A file for one platform (`hand-open.windows.svg`) only where a palette is not enough.
- **The precise crosshair** is drawn in code, whole-pixel rectangles, with invariants held at every size. Its hotspot pixel and the ring round it are empty. Its arms are an odd number of pixels wide and centred. So the pixel being picked is never covered. It is the pointer of an area being drawn, with no badge.
- **The other bases** are SVG files in `crates/ui/assets/pointers/` on a 24-unit grid, as Lucide's icons, each naming its source and licence ([0064](0064-licences-gplv3-darktables-provenance-and-bundled-fonts.md)), rendered by resvg at the exact pixel size ([0036](0036-the-design-system.md)).
- **A Geometry cursor's pointer** is its Toolbar icon, drawn as the whole pointer, with no crosshair and no arrow: the icon's own SVG strokes in two layers on the 24-unit box, an edge layer 5.4 wide in the palette's outline under a fill layer 3.0 wide in its fill, round caps and joins, the icon at 0.9 of the box. It is made from the icon's file at run time, so a new icon has its pointer with nothing more to draw. Its hotspot is the box's centre: a press acts on the whole photo, and a drag turns it about the photo's pivot, so no tip of the pointer is where it acts. The box is the system arrow's, the same as the precise pointer's. Where no art is drawn its fallback is the system's arrow, and the overlay's badge shows the icon.
- **A picker's pointer** is its cursor's icon, a pipette with its mark (`pick-white-balance`, `pick-exposure`, …) or the plain pipette, drawn as a Geometry cursor's is, in the same two layers and the same palette and shadow, but smaller and up from the box's bottom left: `translate(0.55 2.2) scale(0.76)` on the 24-unit box, which keeps the whole icon, its mark included, inside the box. Its hotspot is (1, 22) of the box, scaled with it on a whole pixel: below the pipette tip, where the tip's outer edge ends about 1.5 units short of the hotspot pixel's centre, and where the pixel being picked is. The hotspot pixel and the ring round it are empty, as the crosshair's are, so the pointer never covers the pixel being picked, and the art itself keeps clear of that ring at every box from 24 pixels up, so clearing it takes none of the icon (only the shadow's faint tail); the hotspot is kept one pixel inside the image, as validation asks. It has no badge and no flip: with the hotspot at the bottom left, every edge of the photo can be reached. Where no art is drawn its fallback is the system's crosshair, and the overlay's badge shows the icon, flipped near the photo's edge.
- **Badges** are the existing icons, stroked twice, in the palette's outline at a halo's width, then in its fill: told apart by glyph, never by hue.
- **Windows' shadow:** Windows adds none to a custom pointer, so the art draws its own, where Windows' pointer shadow is on.

### Size and colours from the system

Never Interface size or the theme:

- **The box** `B` = the system pointer's size × the display's native pixels per point: physical pixels on Windows and Linux, points on the Mac, whose system scales it by Pointer size itself.
- **On Windows** the system pointer's size is `CursorBaseSize` (32 + 16 × (step − 1)) × the display's scale. `LoadImageW`, `GetCursorInfo` and `SM_CXCURSOR` report step 1's size × the scale whatever the step, so none of them reads the size drawn. Windows enlarges a custom pointer by the step itself, by about `CursorBaseSize` / 32, as it does its own. So the art's `B` is step 1's box, 32 × the scale, which Windows brings to the system pointer's size. The overlay's fallback badge, which Windows does not enlarge, is sized from `CursorBaseSize` × the scale.
- **On Linux** `XCURSOR_SIZE`, the settings portal's `cursor-size`, KDE's `kcminputrc` or X11's resources, × the scale on Wayland. **On the Mac** the system crosshair's size, 24 points.
- **The canvas** is round(1.5 × `B`) for a badged pointer and `B` otherwise; **the badge** round(0.5 × `B`); **the hotspot** on a whole pixel.

### Validation and the cap

An image leaves `apertrust-ui` only with a length of exactly w × h × 4, its hotspot inside it, and at most **512 pixels a side**, which Windows takes. Past the cap the pointer is its system shape, and a badge the overlay's.

### The fallback

**The overlay's badge,** sized and placed from the system pointer's box (on Windows `CursorBaseSize` × the scale, not the art's `B`). It is 0.5 of the box across and 0.5 of it from the hotspot, in points, beside the system shape, wherever no pointer image can be made. On the Mac it stays at the 24-point box whatever Pointer size, which no public API reads. It is drawn:

- Touch mode, where a finger has no pointer and the overlay's badge stands alone;
- the web client, until its CSS pointers;
- egui's immediate viewports;
- a style Apertrust cannot follow: Windows' Inverted, and Black wherever it cannot be told from it, both monochrome masks with no colour bitmap;
- `--safe-mode`, and `interface.system_pointers`, a setting with no page in the Settings dialog, for `--conf` and diagnosis;
- over the cap.

A person's custom pointer colours are followed where the system's arrow can be read (Windows' White and Custom, the theme's arrow on Linux); macOS's own pointer colour keys, undocumented, are read only if a person asks.

### The Mac's route

**`apertrust-display` builds an `NSCursor` of its own,** with 1x and 2x representations, and sets it every frame the art shows, while egui holds the fallback shape, which winit dedupes, so Apertrust's own frames never invalidate winit's cursor rect. When the art stops and egui's shape would not change, `release` invalidates the view's cursor rects so winit sets its own again. The hands stay the system's on the Mac.

AppKit resets that pointer rarely, only at a change of state, and the next frame sets it again. Whether a reset shows, for that one frame, is checked with a 240 fps video in 130.3; if it shows, the Mac keeps the system crosshair and the overlay's badge until egui and winit carry a scale. A scale for custom pointers is proposed upstream to egui (on `CustomCursorImage`) and winit (an `NSImage` sized in pixels over that scale), so the route can go once they carry it.

### The API

- **`request(ctx, Pointer) -> Shown`** stores the request for the frame, per `egui::Context` (each hosted window has its own), and sets its fallback icon at once, so egui's last-wins order and every existing `cursor_icon` test hold unchanged. `Shown::badge_in_pointer` says whether the image carries the badge; the caller's overlay draws its badge only where it does not.
- **`finish(ctx) -> Resolved`,** once a frame after every widget, returns the image when the request is still the frame's choice. egui's own later choice (a text field's I-beam) wins over it. On Windows and Linux it also sets the image with `set_cursor_image`. On the Mac it sets none, and the app routes the images to `apertrust-display`.
- **`set_env(ctx, PointerEnv)`:** the platform, the box, the scale, the palette, the alpha (premultiplied on X11, straight elsewhere) and whether art is allowed, which the app sets at start, as the window gains the focus and as the scale changes.
- **`apertrust_display::pointer::system(window, scale) -> SystemPointer`** gives the box already in physical pixels (points on the Mac), the arrow's colours where they can be read, Windows' shadow and whether the style can be followed, so the app does no unit conversion.
- **`apertrust_display::pointer::set_cursor` and `release`,** the Mac's, take plain bytes and sizes, never an `apertrust-ui` type: the two crates never depend on each other.
- **A cache** in the context keeps each image as one `Arc` frame after frame, so egui-winit, which keys its one custom pointer on the `Arc`, never hands it to the system again.

### One gate

`clippy.toml`'s `disallowed-methods` refuses `egui::Context::set_cursor_icon`, `egui::Context::set_cursor_image`, `egui::Response::on_hover_cursor` and `egui::Response::on_hover_and_drag_cursor` outside `apertrust_ui::pointer`, whose calls each carry an `#[expect(clippy::disallowed_methods, reason = "…")]`.

### Where each part lives

| Part | Where |
| --- | --- |
| The types, the resolver, the art and its rendering, validation, the cache | `apertrust_ui::pointer`, its art in `crates/ui/assets/pointers/` |
| Reading the system pointer; the Mac's `NSCursor` | `apertrust_display::pointer` |
| The glue, once a frame: the environment, `finish`, the Mac's hand-off | The app's `pointers` module |

No new crate, and no new package in `Cargo.lock`: the Windows, AppKit and Linux reads use crates already there.

### The spike's numbers

Measured by hand:

| Question | Measured | Machine |
| --- | --- | --- |
| The Mac's system crosshair | `NSCursor.crosshairCursor` 24 × 24 points, hotspot (11, 11), with 24 × 24 and 48 × 48 pixel representations | M4 MacBook Air, macOS 27.2.1, its display at 2x |
| egui's custom pointer on the Mac | A 96 × 96 pixel image drawn at 96 points: a 32-point box shows at 64 points, soft | The same |
| An `NSCursor` with 1x and 2x representations | Sharp, at the intended size (a 32-point box); at Pointer size 2 crisp and at 4 slightly soft, growing with the size, where egui's stays twice the size and soft | The same |
| AppKit's resets of that `NSCursor`, set every frame | 5 of 2,537 frames over 57 s of scripted use, each at a change of state: 2 as the route was turned on, 1 each on leaving the window, switching apps and Mission Control opening; none on re-entering, becoming key or Mission Control closing; full screen added 3; each set again at the next frame, about 16.7 ms later | The same |
| Full screen | At the top edge the menu bar slides down with the system arrow over it, on both routes; the custom pointer returns in the zone | The same |
| Windows' size | `CursorBaseSize` × the display's scale is the pointer's box, the arrow filling about 0.5 to 0.6 of it; `LoadImageW`, `GetCursorInfo` and `SM_CXCURSOR` stay at step 1's size × the scale | RTX 5060 machine, Windows 11 Pro, one display at 100 and 150 % |
| The cap | A 512-pixel pointer taken: at 200 %, step 15, `GetCursorInfo` reads 512 × 512; Windows enlarges a custom pointer with the pointer size, by about `CursorBaseSize` / 32 | The same machine at 200 %, step 15 |
| `SetThreadCursorCreationScaling` | No change | The same |
| Windows' shadow | None on a custom pointer, `SPI_GETCURSORSHADOW` on | The same |
| Windows' pointer styles | White and Custom: a 32-bit colour bitmap with alpha, Custom's fill the colour chosen; Black and Inverted: monochrome AND and XOR masks, no colour bitmap | The same |
| Windows' hand | The shared hand in a palette swap is as large as `IDC_HAND`, both 48 × 48 at 150 % | The same |
| Wayland's scaling | Drawn 1:1 in physical pixels and sharp at 1.25x and 1.5x, a 32-pixel box about 30 pixels and a 48-pixel one about 46; GNOME's own arrow soft at both | Radeon 780M laptop, Ubuntu 26.04, GNOME 50.1 on Wayland |
| Large pointers on Wayland | No flicker, tearing or lag at 192, 256 and 512 pixels | The same |
| Wayland's cost a frame at 1.5x, the main thread's CPU, 60 fps throughout | None 1.28 ms; 48 pixels 1.36; 144 pixels 1.46; 256 pixels 1.59; 512 pixels 2.60: the image handed over again each frame, which the cache removes | The same |

**Not measured:** whether AppKit's resets show on screen, and the overlay badge's trail in milliseconds (no 240 fps video; by eye no trail either way on GNOME); X11's alpha (no X11 session in GNOME 50, no KDE); KDE and NVIDIA's cursor plane; Windows at 200 % apart from step 15, and two monitors; a Mac custom outline and fill colour. Whether the Windows hand drawn from the shared art looks like a Windows pointer is open: no `hand-open.windows.svg` is drawn unless it is found wanting.

## Options considered

- **Art per platform,** each pointer drawn three times in each system's style: three sets to keep, where one set painted in the system's palette matches each system's own arrow beside it.
- **One neutral set,** in Apertrust's own colours: a pointer unlike the person's own beside it, ignoring the colours they chose.
- **Composing onto the system's own pointer image,** a badge added to the crosshair read from the system: no API returns the shape drawn at the size drawn on Windows, Linux's themes differ, and Adwaita's crosshair still covers the pixel.
- **egui's bitmap on the Mac:** a 1x bitmap soft, a 2x one twice too large (measured above), until egui and winit carry a scale.
- **Waiting for upstream alone:** the Mac's sharpness waits on egui and winit, and Windows' hands and the badge's trail are no upstream matter.
- **The badge kept in the overlay,** as built or sized from the system pointer: it trails the pointer, and the system crosshair still covers the pixel on some themes; kept as the fallback.
- **A pointer setting of Apertrust's own, visible in Settings:** a choice nobody should need, since the system's size and colours are followed; a key with no page remains for diagnosis.
- **No custom pointers at all:** the four faults stay.

## Consequences

- **[0104](0104-cursors-one-chosen-at-a-time-in-a-well-on-the-toolbar.md):** a picker cursor's pointer over the photo is the picker's own icon (`Pointer::Picker`), a click's and a drag's alike, the overlay drawing the icon as a badge by the system's crosshair only where no pointer image can be made; while a new area is drawn it is the precise crosshair alone, over a corner of the area and while one is dragged the system's diagonal resize pointer for that corner, and with A held the hands; an Orientation turn's and Freehand rotation's is the cursor's own icon (`Pointer::Cursor`), the overlay drawing it as a badge by the system's arrow where no image can be made; `CursorOwner::pointer` lets an owner choose its cursor's pointer, with Copy and apply (Phase 3), and a cursor that cannot act shows its own pointer with the cannot badge once its art exists, else the not-allowed pointer.
- **[0079](0079-colour-pickers-one-api-for-tools-and-the-colour-picker.md):** over the photo the picker's own icon as the pointer, the precise crosshair while an area is drawn, and over a picker's corner, and while one is dragged, that corner's diagonal resize pointer in place of darktable's move pointer.
- **[0036](0036-the-design-system.md):** the design system holds pointer art beside the icons.
- **The code,** step by step ([roadmap.md](../roadmap.md#pointers)):
  - 130.1: `apertrust_display::pointer`'s reads and the app's environment;
  - 130.2: `apertrust_ui::pointer` with every call site moved to it, the gate, `interface.system_pointers` in the settings schema, About's version line the arrow, and the panning hands on Windows, the first art;
  - 130.3: the pickers' pointers on Windows and Linux, and the Mac's route;
  - a Geometry cursor's icon as its pointer, on the same routes.

  Later pointers land with their features:
  - the section header's drag asks for `Hand { closed: true }`;
  - Rotate and Perspective's structure lines ask for `Cell` and its deselecting for `NotAllowed` (Freehand rotation's line `Precise { badge: None }` from 130.2);
  - Copy and apply ask for `Badged`;
  - thumbnail drags inside the app ask for the hands, `Badged` and `NoDrop`;
  - masks and retouch ask for `Brush`, `Pen` and `Target` with the overlay's circles;
  - the web client gets CSS pointers from the same art.
- **On Windows,** the art is drawn at step 1's box and Windows enlarges it with the pointer size, so at a large step it is as soft as Windows' enlargement makes it. Whether that enlargement can be avoided, so the art is drawn sharp at the full size, is a hand check on the RTX 5060 machine with 130.3's art.
- **The docs:** [gui.md](../gui.md#pointers) holds the design, [cursors.md](../cursors.md#on-the-photo) and [pickers.md](../pickers.md#on-the-photo) each cursor's and picker's pointer, [crates.md](../crates.md) the modules and `apertrust-display`'s row. The agent kit's `desktop-architecture` and `ui-conventions` gain the rule that pointers go only through `apertrust_ui::pointer`, by meaning, with a fallback.
