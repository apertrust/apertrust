#!/usr/bin/env python3
# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow", "numpy"]
# ///
# Apertrust, a free, non-destructive, cross-platform raw photo editor
# Copyright (C) 2026  Apertrust developers
#
# This program is free software: you can redistribute it and/or modify
# it under the terms of the GNU General Public License as published by
# the Free Software Foundation, either version 3 of the License, or
# (at your option) any later version.
#
# This program is distributed in the hope that it will be useful,
# but WITHOUT ANY WARRANTY; without even the implied warranty of
# MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE.  See the
# GNU General Public License for more details.
#
# You should have received a copy of the GNU General Public License
# along with this program.  If not, see <http://www.gnu.org/licenses/>.

# Renders the photos of the tools' header tooltips (decision 180) as
# data/tool-photos/photos.toml says: downloads each raw into test-images/tool-photos,
# which git ignores, renders it with apertrust-cli, and writes data/tool-photos/<tool>.jpg
# at 480 × 320, or at 960 × 640 into DIR for the Guide with --guide. The seam of a split
# is drawn into the photo; its Before and After, and Orientation's turn mark, the tooltip
# draws. Needs Pillow and NumPy, which uv brings:
#   uv run tools/render-tool-photos.py [--guide DIR] [TOOL ...]
#   APERTRUST_CLI: the apertrust-cli to render with, target/release/apertrust-cli

import argparse
import math
import os
import subprocess
import sys
import tomllib
import urllib.request
from pathlib import Path

import numpy as np
from PIL import Image, ImageDraw

ROOT = Path(__file__).resolve().parent.parent
PHOTOS = ROOT / "data" / "tool-photos"
RAWS = ROOT / "test-images" / "tool-photos"
CLI = os.environ.get("APERTRUST_CLI", str(ROOT / "target" / "release" / "apertrust-cli"))
# A client name of no one's, as the forum asks of scripts.
AGENT = "Mozilla/5.0 (compatible; apertrust-tool-photos)"
QUALITY = dict(quality=82, optimize=True, progressive=True)
# Every render's tone mapper, so that a maintainer whose default is AgX still gets a before and
# an after that differ by the tool alone.
TONE_MAPPER = "dynamic_range.method=sigmoid"


def raw(tool, entry):
    """The tool's raw, downloaded once."""
    suffix = Path(entry.get("raw_name", entry["raw"])).suffix
    path = RAWS / f"{tool}{suffix}"
    if not path.exists():
        RAWS.mkdir(parents=True, exist_ok=True)
        url = entry["raw"].replace(" ", "%20")
        request = urllib.request.Request(url, headers={"User-Agent": AGENT})
        with urllib.request.urlopen(request) as response:
            path.with_suffix(".part").write_bytes(response.read())
        path.with_suffix(".part").rename(path)
    return path


def render(tool, entry, sets, skips, out):
    """One render of the raw at the entry's width, the controls set and operations left out,
    on Sigmoid whatever tone mapper the machine's settings default to."""
    out.unlink(missing_ok=True)  # apertrust-cli never overwrites
    cmd = [CLI, "export", "--width", str(entry["width"]), "-o", str(out)]
    for value in [TONE_MAPPER, *sets]:
        cmd += ["--set", value]
    for operation in skips:
        cmd += ["--skip", operation]
    subprocess.run(cmd + [str(raw(tool, entry))], check=True, capture_output=True)
    return Image.open(out).convert("RGB")


def region(image, crop, size):
    """The 3:2 part `crop` keeps, [x, y, width] centred at x, y, or the middle, at `size`."""
    w, h = image.size
    tw, th = size
    if crop:
        cx, cy, fw = crop
        bw = w * fw
        bh = bw * th / tw
        x0 = min(max(cx * w - bw / 2, 0), w - bw)
        y0 = min(max(cy * h - bh / 2, 0), h - bh)
    elif w * th / tw <= h:
        bw, bh = w, w * th / tw
        x0, y0 = 0, (h - bh) / 2
    else:
        bw, bh = h * tw / th, h
        x0, y0 = (w - bw) / 2, 0
    box = (round(x0), round(y0), round(x0 + bw), round(y0 + bh))
    return image.crop(box).resize(size, Image.LANCZOS)


def seam(image):
    """The white seam down the middle of a split."""
    w, h = image.size
    ImageDraw.Draw(image).rectangle((w // 2 - 1, 0, w // 2, h), fill=(255, 255, 255))
    return image


def halves(left, right):
    out = left.copy()
    w, h = out.size
    out.paste(right.crop((w // 2, 0, w, h)), (w // 2, 0))
    return seam(out)


def mosaic(image):
    """Each pixel keeping one channel, as a Bayer sensor records it (RGGB)."""
    a = np.asarray(image).copy()
    y, x = np.mgrid[0 : a.shape[0], 0 : a.shape[1]]
    red = (y % 2 == 0) & (x % 2 == 0)
    blue = (y % 2 == 1) & (x % 2 == 1)
    a[..., 0][~red] = 0
    a[..., 2][~blue] = 0
    a[..., 1][red | blue] = 0
    return Image.fromarray(a)


def structure_lines(base, entry, size):
    """Rotate and Perspective's Vertical structure lines: solid between hollow end circles,
    dashed beyond them to the edges, white over a dark halo, drawn at four times and
    scaled down."""
    top, bottom = entry["band"]
    f = base.width / 1200
    photo = base.crop((0, int(top * f), base.width, int(bottom * f))).resize(size, Image.LANCZOS)
    tw, th = size
    pt, ss = tw / 480, 4
    overlay = Image.new("RGBA", (tw * ss, th * ss), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    scale = tw / 1200 * ss

    def at(y, slope, offset):
        return ((offset + slope * y) * scale, (y - top) * scale)

    for colour, width in (((0, 0, 0, 115), 7), ((255, 255, 255, 235), 3)):
        width = round(width * pt * ss)
        for slope, offset, start, end in entry["lines"]:
            a, b = at(start, slope, offset), at(end, slope, offset)
            draw.line((a, b), fill=colour, width=width)
            for s, e in ((a, at(top, slope, offset)), (b, at(bottom, slope, offset))):
                length = math.dist(s, e)
                ux, uy = (e[0] - s[0]) / length, (e[1] - s[1]) / length
                dash, t = 6 * pt * ss, 12 * pt * ss
                while t < length:
                    t2 = min(t + dash, length)
                    draw.line(((s[0] + ux * t, s[1] + uy * t), (s[0] + ux * t2, s[1] + uy * t2)), fill=colour, width=width)
                    t += 2 * dash
            dot = (2.5 if colour[0] else 4.5) * pt * ss
            for p in (a, b):
                r = 11 * pt * ss
                draw.ellipse((p[0] - r, p[1] - r, p[0] + r, p[1] + r), outline=colour, width=width)
                draw.ellipse((p[0] - dot, p[1] - dot, p[0] + dot, p[1] + dot), fill=colour)
    overlay = overlay.resize(size, Image.LANCZOS)
    return Image.alpha_composite(photo.convert("RGBA"), overlay).convert("RGB")


def crop_frame(base, entry, size):
    """The Crop frame on the photo: outside darkened, a white outline over a dark halo, L
    handles at the corners and bars at the edges' middles."""
    w, h = base.size
    bw, bh = (w, round(w * 2 / 3)) if h * 3 >= w * 2 else (round(h * 3 / 2), h)
    photo = base.crop(((w - bw) // 2, (h - bh) // 2, (w - bw) // 2 + bw, (h - bh) // 2 + bh))
    photo = photo.resize(size, Image.LANCZOS)
    tw, th = size
    s = tw / 480 * 4
    overlay = Image.new("RGBA", (tw * 4, th * 4), (0, 0, 0, 0))
    draw = ImageDraw.Draw(overlay)
    fx, fy, fw = entry["frame"]
    x0, y0, x1, y1 = fx * s, fy * s, (fx + fw) * s, (fy + fw * 2 / 3) * s
    for box in ((0, 0, tw * 4, y0), (0, y1, tw * 4, th * 4), (0, y0, x0, y1), (x1, y0, tw * 4, y1)):
        draw.rectangle(box, fill=(0, 0, 0, 130))
    draw.rectangle((x0, y0, x1, y1), outline=(0, 0, 0, 90), width=round(4 * s))
    draw.rectangle((x0 + s, y0 + s, x1 - s, y1 - s), outline=(255, 255, 255, 230), width=round(2 * s))
    white = (255, 255, 255, 245)
    arm, thick, bar = 16 * s, 4 * s, 14 * s
    for cx, cy, sx, sy in ((x0, y0, 1, 1), (x1, y0, -1, 1), (x0, y1, 1, -1), (x1, y1, -1, -1)):
        for dx, dy in ((arm, thick), (thick, arm)):
            draw.rectangle((min(cx, cx + sx * dx), min(cy, cy + sy * dy), max(cx, cx + sx * dx), max(cy, cy + sy * dy)), fill=white)
    mx, my = (x0 + x1) / 2, (y0 + y1) / 2
    for box in (
        (mx - bar / 2, y0, mx + bar / 2, y0 + thick),
        (mx - bar / 2, y1 - thick, mx + bar / 2, y1),
        (x0, my - bar / 2, x0 + thick, my + bar / 2),
        (x1 - thick, my - bar / 2, x1, my + bar / 2),
    ):
        draw.rectangle(box, fill=white)
    overlay = overlay.resize(size, Image.LANCZOS)
    return Image.alpha_composite(photo.convert("RGBA"), overlay).convert("RGB")


def bilinear(a, sy, sx):
    """`a` sampled at the fractional rows `sy` and columns `sx`, the edges held."""
    h, w = a.shape[:2]
    sy = np.clip(sy, 0, h - 1)
    sx = np.clip(sx, 0, w - 1)
    y0, x0 = np.floor(sy).astype(int), np.floor(sx).astype(int)
    y1, x1 = np.minimum(y0 + 1, h - 1), np.minimum(x0 + 1, w - 1)
    fy, fx = (sy - y0)[..., None], (sx - x0)[..., None]
    top = a[y0, x0] * (1 - fx) + a[y0, x1] * fx
    bottom = a[y1, x0] * (1 - fx) + a[y1, x1] * fx
    return top * (1 - fy) + bottom * fy


def lens_fault(base, entry, size):
    """The render on the right; on the left the same with barrel distortion and dark
    corners added, the fault Lens Correction takes away."""
    tw, th = size
    w0, h0 = base.size
    cx, cy, fw = entry["crop"]
    cw = fw * w0
    ch = cw * th / tw
    x0 = min(max(cx * w0 - cw / 2, 0), w0 - cw)
    y0 = min(max(cy * h0 - ch / 2, 0), h0 - ch)
    scale = cw / tw
    small = base.resize((round(w0 / scale), round(h0 / scale)), Image.LANCZOS)
    a = np.asarray(small).astype(np.float32)
    yy, xx = np.mgrid[0:th, 0:tw].astype(np.float32)
    nx = (xx + 0.5) / tw * 2 - 1
    ny = ((yy + 0.5) / th * 2 - 1) * (th / tw)
    r2 = (nx * nx + ny * ny) / (1 + (th / tw) ** 2)
    f = 1 + entry["barrel"] * r2
    sx = x0 + (nx * f + 1) / 2 * cw
    sy = y0 + (ny * f / (th / tw) + 1) / 2 * ch
    fault = bilinear(a, sy / scale, sx / scale) * (1 - entry["darken"] * r2**1.3)[..., None]
    left = Image.fromarray(np.clip(fault, 0, 255).astype(np.uint8))
    box = (round(x0 / scale), round(y0 / scale), round(x0 / scale) + tw, round(y0 / scale) + th)
    right = small.crop(box).resize(size)
    return halves(left, right)


def photo(tool, entry, size, work):
    kind = entry.get("render", "split")
    if kind == "split":
        before = render(tool, entry, entry["before"], entry.get("before_skip", []), work / f"{tool}-b.jpg")
        after = render(tool, entry, entry["after"], [], work / f"{tool}-a.jpg")
        return halves(region(before, entry.get("crop"), size), region(after, entry.get("crop"), size))
    one = render(tool, entry, entry.get("after", []), [], work / f"{tool}.jpg")
    if kind == "mosaic":
        after = region(one, entry.get("crop"), size)
        # The mosaic at a quarter, so each photosite reads as 4 × 4 pixels.
        sensor = mosaic(after.resize((size[0] // 4, size[1] // 4), Image.LANCZOS)).resize(size, Image.NEAREST)
        return halves(sensor, after)
    if kind == "one":
        return region(one, entry.get("crop"), size)
    if kind == "structure_lines":
        return structure_lines(one, entry, size)
    if kind == "crop_frame":
        return crop_frame(one, entry, size)
    if kind == "lens_fault":
        return lens_fault(one, entry, size)
    sys.exit(f"{tool}: render {kind!r} is none of split, mosaic, one, structure_lines, crop_frame or lens_fault")


def main():
    parser = argparse.ArgumentParser(description="Render the tools' header tooltip photos.")
    parser.add_argument("--guide", type=Path, help="write 960 × 640 photos for the Guide into this folder")
    parser.add_argument("tools", nargs="*", help="only these tools")
    args = parser.parse_args()
    manifest = tomllib.loads((PHOTOS / "photos.toml").read_text(encoding="utf-8"))
    entries = {tool: entry for tool, entry in manifest.items() if isinstance(entry, dict)}
    unknown = set(args.tools) - set(entries)
    if unknown:
        sys.exit(f"no photo for {', '.join(sorted(unknown))}")
    size, out = ((960, 640), args.guide) if args.guide else ((480, 320), PHOTOS)
    out.mkdir(parents=True, exist_ok=True)
    work = RAWS / "renders"
    work.mkdir(parents=True, exist_ok=True)
    for tool, entry in entries.items():
        if args.tools and tool not in args.tools:
            continue
        photo(tool, entry, size, work).save(out / f"{tool}.jpg", **QUALITY)
        print(tool)


if __name__ == "__main__":
    main()
