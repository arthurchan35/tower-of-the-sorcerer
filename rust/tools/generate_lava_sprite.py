#!/usr/bin/env python3
"""Rebuild the original, seamless lava tile. Requires only Python's standard library."""

import argparse
from pathlib import Path
import struct
import zlib

# Hand-drawn cooling crust, molten coral, and a few short, hot channels.
# Each mark covers 2×2 texels; the flows continue across opposite edges.
GRID = """\
mss##smcccccmmmm
s####schhhhccccc
####mchhmmmmss##
##smc*mmmssssss#
ssm**mms##ssmmss
mmh*cms###smcccc
hhhcmms###schhcc
mmmmmms##ssh*mcm
mmcccmmmschh*mmm
chccmmmchhhcmmmc
mmmsssmmmmmmmmch
mss####sssmmmchm
msssss###ssmmmmm
mmmmmmsssmmcccmm
mmmcccccmmchcmmm
mmmsssschhhcmmmm
""".splitlines()
PALETTE = dict(zip("#smch*", map(bytes.fromhex,
    ("873735", "b34638", "d3583d", "e66f49", "f68b50", "ffb56c")), strict=True))
TARGET = Path(__file__).resolve().parents[1] / "assets/sprites/Lava-Terrain.png"


def chunk(kind, body):
    return (struct.pack(">I", len(body)) + kind + body
            + struct.pack(">I", zlib.crc32(kind + body)))


def tile():
    assert len(GRID) == 16 and all(len(row) == 16 for row in GRID)
    # RGB (no alpha): even a cooled patch is part of the solid lava cell.
    rows = b"".join((b"\0" + b"".join(PALETTE[p] * 2 for p in row)) * 2 for row in GRID)
    return (b"\x89PNG\r\n\x1a\n"
            + chunk(b"IHDR", struct.pack(">2I5B", 32, 32, 8, 2, 0, 0, 0))
            + chunk(b"IDAT", zlib.compress(rows, 9)) + chunk(b"IEND", b""))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify the checked-in PNG")
    data = tile()
    if parser.parse_args().check:
        if data != TARGET.read_bytes():
            raise SystemExit("Lava-Terrain.png differs from its pixel grid")
    else:
        TARGET.write_bytes(data)
