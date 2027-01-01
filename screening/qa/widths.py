"""Measure wrapping risk under narrow and wide East Asian Ambiguous policies."""
import gzip
import json
from pathlib import Path
import re
import unicodedata

archive = Path(__file__).resolve().parents[1] / "frames.json.gz"
with gzip.open(archive) as source:
    frames = json.load(source)
ansi = re.compile(r"\x1b\[[0-9;]*[Km]")
for policy in ("WF", "WFA"):
    overflow = []
    for index, frame in enumerate(frames):
        for y, row in enumerate(frame):
            text = ansi.sub("", row)
            width = sum(1 + (unicodedata.east_asian_width(c) in policy) for c in text)
            if width > 80:
                overflow.append((width, index, y, text))
    print(policy, len(overflow), "rows across", len({e[1] for e in overflow}), "frames")
    if overflow:
        print("widest", max(overflow))
        print("first", overflow[0])

# A replacement glyph can advance two cells on some rendering paths.
# This deliberately models a failure, not the Unicode width of Braille.
for label, substitute in (("double-width replacement", 2), ("one-cell tofu", 1)):
    affected = set()
    wrapped = set()
    for index, frame in enumerate(frames):
        for row in frame[:20]:
            text = ansi.sub("", row)
            if not any(0x2800 <= ord(c) <= 0x28FF for c in text):
                continue
            affected.add(index)
            width = sum(substitute if 0x2800 <= ord(c) <= 0x28FF
                        else 1 + (unicodedata.east_asian_width(c) in "WF") for c in text)
            if width > 80:
                wrapped.add(index)
    print(label, len(affected), "affected frames,", len(wrapped), "would exceed 80 columns")
