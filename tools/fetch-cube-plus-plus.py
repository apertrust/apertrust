#!/usr/bin/env python3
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

# Downloads the subset of Cube++ (Ershov et al., CC BY 4.0, Zenodo record 4153431) that
# `apertrust-golden white-balance-measure` measures White balance's light estimate on
# (decision 156): the 459 raws tools/cube-plus-plus/files.txt lists (about 12 GB), with
# the set's gt.csv and properties.csv, into test-images/cube-plus-plus, which git
# ignores, or DIR. The raws are read out of the set's archives by HTTP ranges, one
# request a raw, each inflated and checked against its archive's CRC-32 and size, which
# catch a corrupt download, not a changed archive; a raw already present with its size
# is skipped. tools/cube-plus-plus/README.md, the set's licence and how the subset was
# chosen, is copied there as README.md, the list as files.txt. Standard library only.
#   tools/fetch-cube-plus-plus.py [DIR]     CUBE_JOBS: raws fetched at a time, 6

import hashlib
import os
import shutil
import struct
import sys
import time
import urllib.error
import urllib.request
import zipfile
import zlib
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
LIST = ROOT / "tools" / "cube-plus-plus" / "files.txt"
RECORD = "https://zenodo.org/api/records/4153431/files"
# markup.zip holds gt.csv and properties.csv; its SHA-256.
MARKUP_SHA256 = "1794c9b35eb422b67d958b2de301df9c1411a56956bce29a2137cff9c5438062"
RETRIES = 5


class HttpsOnly(urllib.request.HTTPRedirectHandler):
    """Follows redirects, but only to https."""

    def redirect_request(self, req, fp, code, msg, headers, newurl):
        if not newurl.startswith("https://"):
            raise urllib.error.URLError(f"redirect to {newurl}, not https")
        return super().redirect_request(req, fp, code, msg, headers, newurl)


OPENER = urllib.request.build_opener(HttpsOnly)


def download(url, first=None, last=None):
    """The bytes of url, or of its range first to last, retried on failure."""
    request = urllib.request.Request(url)
    if first is not None:
        request.add_header("Range", f"bytes={first}-{last}")
    for attempt in range(RETRIES + 1):
        try:
            with OPENER.open(request, timeout=120) as response:
                return response.read()
        except (urllib.error.URLError, OSError):
            if attempt == RETRIES:
                raise
            time.sleep(2**attempt)


def inflate(chunk, compressed, size, crc):
    """One archive member from the bytes at its local header, as fetched: skips the
    header, inflates the member and returns it if its CRC-32 and size are the archive's."""
    signature, *_, name, extra = struct.unpack("<IHHHHHIIIHH", chunk[:30])
    if signature != 0x04034B50:
        raise ValueError("no local header")
    start = 30 + name + extra
    member = zlib.decompressobj(-15).decompress(chunk[start : start + compressed], size + 1)
    if len(member) != size or zlib.crc32(member) != crc:
        raise ValueError("CRC-32 or size mismatch")
    return member


def fetch_one(dest, line):
    """Fetches one raw of the list: IMAGE ARCHIVE OFFSET COMPRESSED SIZE CRC32."""
    image, archive, offset, compressed, size, crc = line.split()
    offset, compressed, size, crc = int(offset), int(compressed), int(size), int(crc, 16)
    file = dest / "CR2" / f"{image}.CR2"
    if file.is_file() and file.stat().st_size == size:
        return True
    print(f"fetching {image}", flush=True)
    # The local header, its name and extra fields (under 512 bytes) and the member.
    last = offset + 30 + 512 + compressed - 1
    try:
        chunk = download(f"{RECORD}/{archive}/content", offset, last)
    except (urllib.error.URLError, OSError):
        print(f"download failed: {image}", file=sys.stderr, flush=True)
        return False
    try:
        member = inflate(chunk, compressed, size, crc)
    except (ValueError, zlib.error):
        print(f"not as the archive lists it: {image}", file=sys.stderr, flush=True)
        return False
    part = file.with_name(file.name + ".part")
    part.write_bytes(member)
    part.replace(file)
    return True


def fetch_markup(dest):
    """markup.zip, checked against its SHA-256, and gt.csv and properties.csv from it."""
    markup = dest / "markup.zip"
    if not markup.is_file() or hashlib.sha256(markup.read_bytes()).hexdigest() != MARKUP_SHA256:
        print("fetching markup.zip", flush=True)
        data = download(f"{RECORD}/markup.zip/content")
        if hashlib.sha256(data).hexdigest() != MARKUP_SHA256:
            sys.exit("checksum mismatch: markup.zip")
        part = markup.with_name("markup.zip.part")
        part.write_bytes(data)
        part.replace(markup)
    with zipfile.ZipFile(markup) as archive:
        for name in ("gt.csv", "properties.csv"):
            (dest / name).write_bytes(archive.read(f"Cube++/{name}"))


def main():
    if len(sys.argv) > 2:
        sys.exit(f"usage: {sys.argv[0]} [DIR]")
    dest = Path(sys.argv[1]) if len(sys.argv) > 1 else ROOT / "test-images" / "cube-plus-plus"
    (dest / "CR2").mkdir(parents=True, exist_ok=True)
    fetch_markup(dest)
    # Each raw is one ranged request, which Zenodo serves slowly: several at a time.
    lines = [line for line in LIST.read_text().splitlines() if line.strip()]
    with ThreadPoolExecutor(int(os.environ.get("CUBE_JOBS", "6"))) as pool:
        results = list(pool.map(lambda line: fetch_one(dest, line), lines))
    # The set's licence and the subset's list, beside the raws.
    for file in LIST.parent.iterdir():
        shutil.copyfile(file, dest / file.name)
    return 0 if all(results) else 1


if __name__ == "__main__":
    sys.exit(main())
