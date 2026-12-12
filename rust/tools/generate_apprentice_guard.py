#!/usr/bin/env python3
"""Rebuild the port's two-frame copper guard sprite, using only the standard library."""

import argparse
from pathlib import Path
import struct
import zlib

TARGET = Path(__file__).resolve().parents[1] / "assets/sprites/Apprentice-Guard.png"
PALETTE = {".": bytes(4)}
PALETTE.update((mark, bytes.fromhex(rgb) + b"\xff") for mark, rgb in zip(
    "#scthbmv", "292330 784536 bc6944 eba66b ffe2a5 334052 597585 9bb2b2".split(), strict=True))

# The helmet, mail, and shield have separate silhouettes. Keep both feet planted
# while the helmet settles one pixel and the shield rises two on the second beat.
BOOTS = """
..###bb##..##bbb##..
..#mvbmb#..#mbbms#..
..#mmbbb#..#mmmbb#..
..#tcss#....#tcss#..
..#ctcs#....#ctcs#..
..#cscs#....#scsc#..
.##ttcs#....#sscc##.
#tcccss#....#ctcccs#
########....########
"""
BODY = """
.....##bbbmmm##..
...##htcmmvvmmc##.
..#hhttcbbmmmmccs#
.#htcccssbmbmbtcs#
.#tccss#cttccctcs#
..#ssbb#tccscctcs#
..#vmmb#tttccsscs#
..#mmvb#cscsccss#.
..#mbmb#htcccsss#.
.##htc##bbhhtbbb#.
#tccss##bshttsbs#.
#ccsc#..#tcsccs#..
.####...#cssscs#..
........#######...
"""
HELMET = """
......####.....
....##httc##...
...#hhttcccs#..
..#hhtctcccss#.
..#httctcccss#.
..#ttcctcssss#.
.##hhttccctcc##
#httttttttcccss#
.##bbbbtcbbmb##
..#mhb#cchbbm#.
..#cbs#ccs#cs#.
..#tcbbssbbcs#.
...#tcbvmvbs#..
....#cssmss#...
.....######....
"""
SHIELD = """
..#######..
.#hhhttcc#.
#htcccttcs#
#tcsccstcs#
#tcsc##tcs#
#tcs#vh#cs#
#tcs#mb#cs#
#tcss##ccs#
.#tcscccs#.
.#ttcccss#.
..#tccss#..
...#tcs#...
....#s#....
.....#.....
"""


def pose(lowered):
    board = [["."] * 32 for _ in range(32)]

    def stamp(x, y, art):
        for dy, row in enumerate(art.strip().splitlines()):
            for dx, mark in enumerate(row):
                if mark != ".":
                    board[y + dy][x + dx] = mark

    stamp(4, 21, BOOTS)
    stamp(2, 12 + lowered, BODY)
    stamp(7, 1 + lowered, HELMET)
    stamp(19, 14 - 2 * lowered, SHIELD)
    return board


def chunk(tag, data):
    return (struct.pack(">I", len(data)) + tag + data
            + struct.pack(">I", zlib.crc32(tag + data)))


def sheet():
    rows = bytearray()
    for left, right in zip(pose(0), pose(1), strict=True):
        rows.extend(b"\0" + b"".join(PALETTE[p] for p in left + right))
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">2I5B", 64, 32, 8, 6, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify the checked-in PNG")
    if parser.parse_args().check:
        if sheet() != TARGET.read_bytes():
            raise SystemExit("Apprentice-Guard.png differs from the guard poses")
    else:
        TARGET.write_bytes(sheet())
