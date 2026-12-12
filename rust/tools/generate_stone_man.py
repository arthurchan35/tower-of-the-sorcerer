#!/usr/bin/env python3
"""Draw the two original Stone Man idle poses, using only the standard library."""

import argparse
from pathlib import Path
import struct
import zlib

TARGET = Path(__file__).resolve().parents[1] / "assets/sprites/Stone-Man.png"
# Basalt joints, blue-grey stone and pale lichen. Amber eyes sit under a chipped brow.
PALETTE = {".": bytes(4)}
PALETTE.update((mark, bytes.fromhex(rgb) + b"\xff") for mark, rgb in zip(
    "#dsmlhpg", "272938 404455 59626c 758284 99a7a0 bfc9b1 e0dcb8 efab54".split(), strict=True))

HEAD = """
....######....
..##hhllmm##..
.#hhlllmsllm#.
#hllmmmmmsms#.
#llmd#llmdds#.
#d#g#smm#g#d#.
.#dmslmmsdd#..
.#mmlsddsms#..
..#lmmdmdm#...
...#llmms#....
....#####.....
"""
CHEST = """
....#####.......
..##hlllm###....
.#hllmm#lllm##..
#hhllms#lllmmh#.
#lllms##mllmms#.
#mmms#llmlmmms#.
.#ss#hlllmmssd#.
..#d#llmssddm#..
..#ms#sddmmls#..
..#lmm##mmlss#..
...#lms#mmss#...
....#dm#ssd#....
.....######.....
"""
LEFT_ARM = """
...####...
..#phlm##.
.#hhllmms#
#hllm#lms#
#llms#msd#
.#sssddd#.
..#ddm##..
..#mmmd#..
.#lmmss#..
.#mssdd#..
.##ddd#...
.#hllms#..
#hllmmss#.
#lmm#sds#.
#sm#msds#.
.#s#ssdd#.
..######..
"""
RIGHT_ARM = """
..#####..
.#llmlm#.
#hllmmms#
#mlmsmss#
#ssmmsds#
.#ddssd#.
..##dd#..
..#lms#..
..#mmsd#.
..#sddd#.
..#d#dd#.
.#lllms#.
#hllmmss#
#llm#sms#
#sm#msds#
.#s#sdd#.
..#####..
"""
LEGS = """
..#####...#####..
.#llmss#.#lmmms#.
.#llmsd#.#msdms#.
..#mds#...#msd#..
..#dsl#...#dsd#..
.#llms#...#llms#.
#hllmms#.#lllmms#
#llmssd#.#llmssd#
########.########
"""


def pose(settled):
    grid = [["."] * 32 for _ in range(32)]

    def stamp(x, y, block):
        for row, marks in enumerate(block.strip().splitlines(), y):
            for col, mark in enumerate(marks, x):
                if mark != ".":
                    grid[row][col] = mark

    # A slow shift of weight: one fist drops as the opposite shoulder rises.
    # The feet stay planted and the low head moves with the weight-bearing chest.
    stamp(7, 22, LEGS)
    stamp(1, 8 + 2 * settled, LEFT_ARM)
    stamp(22, 9 - 2 * settled, RIGHT_ARM)
    stamp(8 + settled, 10 + settled, CHEST)
    stamp(9 + settled, 1 + settled, HEAD)
    return grid


def chunk(tag, data):
    return (struct.pack(">I", len(data)) + tag + data
            + struct.pack(">I", zlib.crc32(tag + data)))


def sheet():
    rows = b"".join(b"\0" + b"".join(PALETTE[m] for m in a + b)
                    for a, b in zip(pose(0), pose(1), strict=True))
    return (b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", struct.pack(">2I5B", 64, 32, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify the checked-in PNG")
    if parser.parse_args().check:
        if sheet() != TARGET.read_bytes():
            raise SystemExit("Stone-Man.png differs from the stone poses")
    else:
        TARGET.write_bytes(sheet())
