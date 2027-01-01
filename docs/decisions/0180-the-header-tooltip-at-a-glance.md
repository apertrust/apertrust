# 0180. The header tooltip at a glance

## Context

A tool's header tooltip ([gui.md](../gui.md#the-headers-tooltip)) says what the tool is for. Today it holds a description of two or three sentences, then a grid of Kind, Works on and darktable's Input, Process and Output lines. It is hard to read quickly: the grid is facts for people who already know darktable, and nothing shows what the tool does to a photo. The tooltip sits beside the Tools panel, over the photo, and that place stays.

## Decision

**The header tooltip shows, top to bottom:**
1. **The name,** in 13-point Medium, always and never cut. It ties the tooltip to its header from across the gap beside the panel. Where it doesn't fit on one line, it wraps.
2. **A tag,** a pill at the right end of the name line, saying where the tool works. It uses the words Curves and Levels use for where they run ([0151](0151-curves-and-levels-work-on-captured-light-or-final-tones.md)):
   - **Raw data:** input raw;
   - **Captured light:** input and output scene-referred;
   - **Captured light → Final tones:** input scene-referred, output display-referred;
   - **Final tones:** input and output display-referred.

   The tag comes from the tool's facts through the mapping that gives Works on today. Curves and Levels take it from their Works on choice. A utility has no tag. Where the name and the tag don't both fit, the tag goes on its own line under the name, still at the right. Each tag's tint is told apart by its lightness as well as its hue.
3. **What it does,** one line in `text_strong`, at most two in a longer language.
4. **A photo,** 240 × 160 points, 3:2, with 4-point corners:
   - **split down the middle** for a tool that changes the look: the tool off on the left half, on on the right, with Before and After in its bottom corners;
   - **one photo with its shape drawn on it** for a tool that changes the frame: Crop's frame, Rotate and Perspective's lines;
   - **none** for a utility.

   Each tool has a photo of its own, the real photo that shows its work best, never one of the Apertrust sample photos. The photos come from discuss.pixls.us's Play Raw, each under CC BY-SA 4.0. A script renders them with `apertrust-cli`, at the strength of the tool's default or a typical edit, and joins the halves. The app ships each at 480 × 320, about 25 KB, so it shows offline. The Guide shows the same picture at 960 × 640. A tool with no photo yet that shows its work shows none until one is found.
5. **When to reach for it,** one line in `text_secondary`, at most two.
6. **A link** to the tool's page in the Apertrust Guide, "‹Tool› in the Guide", in `accent_text`, under a hairline. It opens the page as Help does ([0097](0097-help-topics-and-the-apertrust-guide.md)). No key is shown.

**Kind and darktable's Input, Process and Output lines leave the tooltip.** The tag takes Works on's place, and the tool's page in the Guide gives the rest.

**Its size and place:**
- 260 points wide: the photo and 10 points of padding at each side.
- Beside the Tools panel, over the photo, its top level with the header's, 8 points from the panel's edge, as now.
- Where that side has under 268 points, it hangs 4 points under the header inside the panel, 4 points in from each side. There it takes the panel's width less those 8 points, at most the 260 it has beside the panel, and the photo scales with it, still 3:2: 232 wide and 212 × 141 at the panel's narrowest, 240. The cap keeps a wide panel from making a tooltip so tall that it flips above the header and covers the panel's tab bar.

**The link can be reached:**
- The tooltip shows after 0.6 s at rest on the header, as now, and moving to the next header within 0.4 s shows the next at once.
- When the pointer leaves the header, the tooltip stays for 0.4 s, long enough to cross the gap. It stays while the pointer is inside it.
- It goes 0.4 s after the pointer has left both, or at once on Esc, a click elsewhere, a scroll or a key.
- The link is the one part that acts on a click. A click anywhere else in the tooltip does nothing and doesn't close it, nor reaches the photo under it. The tooltip never takes the focus.
- From the keys, Help (`help`) opens the Guide page of the tool whose header has the focus, as it does now, with no default key: F1 to F5 are the colour labels.

**Screen readers** hear what it does, when to reach for it, the tag and the link. They hear the name only where the header cuts it, since the header has already said it. The photo is silent, because the first line says what it shows.

All of this is built, in `About` (`crates/ui/src/components/about.rs`) and `tool_photos` (`crates/ui/src/tool_photos.rs`), but the Guide's plate below, which is planned.

## Options considered

- **The tooltip as it is:** its facts serve people who know darktable, and there is nothing to see at a glance.
- **Drawn illustrations in place of photos:** a drawing shows what the tool means to do, not what it does to a real photo, and it would need a style of its own to keep up.
- **Two photos side by side, before and after:** each half is smaller, and the eye has to match two frames. A split keeps one frame.
- **Inside the panel, the panel's full width less 8 points at any width:** a 540-wide panel makes a 524-wide tooltip with a 504 × 336 photo, which flips above the header and covers the tab bar.
- **A wider tooltip, or a 340-wide photo:** the tooltip covers more of the photo people are working on, and a 3:2 photo that wide is too large for a tooltip.
- **The name only when the header cuts it:** the tooltip would be a line shorter, but floating beside the panel it would lose its tie to its header, and the tag would need a line of its own.
- **The tag on its own line under the name, aligned left:** the tag moves with the name's length, so the eye has to look for it.
- **F1 for the Guide, shown in the tooltip:** F1 is the red colour label.

## Consequences

- **The tooltip's code:** `Section::about` and `About` (`crates/ui/src/components/about.rs`) draw the new layout. The `about` theme tokens change to the new sizes. The link opens through `help`'s `Guide`, and the tooltip stays while the pointer crosses to it.
- **The words:** each tool's `tool-<tool>-description` becomes the "what" line. A new `tool-<tool>-when` holds the "when" line. The tags get their own messages. The `tool-kind-…`, `tool-works-…` and `tool-fact-…` messages leave the tooltip. [0172](0172-tooltips-in-photographers-words-never-naming-darktable.md) says where darktable's facts go.
- **The photos:** `tools/render-tool-photos.py` renders them from their raws, each with its settings, as `data/tool-photos/photos.toml` lists them. `apertrust-ui` embeds them and decodes each on first use with `jpeg-decoder`. Their credits go with the app's, under [standards/licences.md](../../standards/licences.md). A test holds that every processing tool has a photo or is listed as a tool without one.
- **The Guide,** planned: each processing tool's page opens with a plate that holds:
  - the same before-and-after photo;
  - the facts that left the tooltip: Kind, Works on, and darktable's Input, Process and Output lines;
  - the photo's credit, as CC BY-SA 4.0 requires: its author, a link to the original post, the licence with its link, and that the photo is adapted.
- **The docs:** [gui.md](../gui.md#the-headers-tooltip) describes the tooltip.
