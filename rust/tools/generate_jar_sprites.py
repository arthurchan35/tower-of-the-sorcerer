#!/usr/bin/env python3
"""Rebuild the four original Jar Shops frames. Only Python's standard library is needed."""

import argparse
import hashlib
from pathlib import Path
import struct
import zlib


# A hand-pixelled grid. Each mark is a 2×2 block in a 32px tile; the profiles
# and decorations stay legible even when the viewport is smaller than the board.
# . transparent, # ink, s shadow, m body, l light, h glaze, * accent.
FRAMES = [
    # An open terracotta crock, with a rolled rim and a carved stair-step band.
    ("31252b 754038 b76345 dd8b62 f2b683 ffddb1", """
................
................
.....######.....
....#hhhlls#....
....#ss##ss#....
...#lhmmmmsm#...
..#lhmmmmmmms#..
.#lhhmmmmmmmms#.
.#lllmmsmmllms#.
.#hmmllshhlssl#.
.#lssmllsmmsms#.
..#lmmlmmmmss#..
...#llmmmmmss#..
....#llllmms#...
.....######.....
................
"""),
    # A square stopper and high neck above a single, bright kiln-flame seal.
    ("292330 6b3742 ad4940 dc7149 f8ac5c ffe4a1", """
................
......####......
.....#hlls#.....
......#ss#......
.....#hlls#.....
.....#lmsm#.....
....#llmmss#....
...#hlmmmsss#...
..#hlmmmhlmss#..
..#lmmmh*lmsm#..
..#lmhl**lhss#..
..#lml***lmss#..
...#lmlhllms#...
....#hllmms#....
.....######.....
................
"""),
    # A two-handled cistern. The negative spaces in the handles and the wave
    # line distinguish it from a bottle without relying on its blue glaze.
    ("242a39 29495d 38758b 68abb3 ade0d2 edf3d1", """
................
.....######.....
....#hhllls#....
.....#msss#.....
..####hllm####..
.#hl#lhmmsmsml#.
.#h.#lmmmms#.l#.
.#l.#hmmlms#.s#.
..##lmmhhlms##..
...#lhhlmhhlm#..
...#hlmmsmlhms#.
....#llmmmmss#..
.....#hllmss#...
....#hhllmms#...
.....#######....
................
"""),
    # A broad, faceted ceremonial urn with a pointed lid and diamond boss.
    ("2c2530 715133 ac7941 d6a04f f2c771 fff0b3", """
................
.......##.......
......#*l#......
.......##.......
.....##hh##.....
...##hhllmm##...
..#hhllllmmmms#.
..############..
.#*hhlllllmmms#.
.#hlmlmhhmslms#.
..#hlmhl*hmssl#.
...#lmlhhmmsl#..
.....#hllms#....
...##hhlmlms##..
...##########...
................
"""),
]

TARGET = Path(__file__).resolve().parents[1] / "assets/sprites/Jar-Shops.png"


def chunk(name, data):
    return (struct.pack(">I", len(data)) + name + data
            + struct.pack(">I", zlib.crc32(name + data)))


def sheet():
    rows = [bytearray() for _ in range(32)]
    for colors, design in FRAMES:
        palette = {".": bytes(4)}
        palette.update((mark, bytes.fromhex(rgb) + b"\xff")
                       for mark, rgb in zip("#smlh*", colors.split(), strict=True))
        grid = design.strip().splitlines()
        assert len(grid) == 16 and all(len(line) == 16 for line in grid)
        for y, line in enumerate(grid):
            scan = b"".join(palette[pixel] * 2 for pixel in line)
            rows[2*y].extend(scan)
            rows[2*y+1].extend(scan)
    raw = b"".join(b"\x00" + row for row in rows)
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">2I5B", 128, 32, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(raw, 9)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--check", action="store_true", help="verify the checked-in PNG")
    data = sheet()
    if cli.parse_args().check:
        if data != TARGET.read_bytes():
            raise SystemExit("Jar-Shops.png differs from its pixel grids")
    else:
        TARGET.write_bytes(data)
    print(f"{hashlib.sha256(data).hexdigest()}  {TARGET.name}")
