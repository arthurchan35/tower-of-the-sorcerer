#!/usr/bin/env python3
"""Generate the game's original turn cues, or verify them byte-for-byte with --check."""
import argparse
import hashlib
import io
from pathlib import Path
import struct
import wave

AUDIO = Path(__file__).resolve().parents[1] / "assets/audio"
RATE = 24000
LENGTHS = {"unlock": 132, "pickup": 171, "melee": 108, "stairs": 418}  # milliseconds


def tone(i, hz):
    # Integer parabolic approximation of a sine. One cycle, zero at each endpoint.
    p = (i * hz * 4 * 8192 // RATE) % (4 * 8192)
    x = 8192 - abs((p + 8192) % (4 * 8192) - 2 * 8192)
    return x * (16384 - abs(x)) // 8192


def pulse(i, start, length, attack, signal):
    t = i - start
    if t < 0 or t >= length:
        return 0
    # Quadratic decay and a ramp on the attack: no abrupt clicks at the file boundary.
    return signal * min(t, attack) * (length - 1 - t) ** 2 // (attack * length ** 2)


def stone_treads(i, noise, low, sole):
    # (heel onset in ms, weight %, sole resonance in Hz, delay to toe in ms).
    # The boot rolls heel-to-toe within each tread, not as two separate taps.
    ms = RATE // 1000
    for start, weight, hz, toe in ((24, 70, 143, 22), (119, 57, 161, 25),
                                   (225, 66, 148, 20), (329, 54, 157, 24)):
        t = i - start * ms
        if not 0 <= t < (toe + 45) * ms:
            continue
        # Stone takes the initial weight with a short, damped knock. Filtered
        # noise supplies most of the sole texture; there's no pitched tail.
        heel = pulse(t, 0, 29 * ms, 2 * ms, tone(t, hz) + sole * 2)
        edge = pulse(t, 0, 10 * ms, ms, (noise - low) // 5)
        roll = pulse(t, 0, 56 * ms, 5 * ms, low)
        scuff = pulse(t, toe * ms, 45 * ms, 5 * ms, low - sole + noise // 8)
        return (heel + edge + roll + scuff) * weight // 100
    return 0


def render(name):
    pcm, seed, low, sole = bytearray(), 0x70A5, 0, 0
    for i in range(LENGTHS[name] * RATE // 1000):
        seed = (1664525 * seed + 1013904223) & 0xffffffff
        noise = (seed >> 16) - 32768
        low += (noise - low) // 5
        if name == "unlock":
            # One latch lifting and settling, not a looping metallic ambience.
            value = (pulse(i, 0, 900, 32, tone(i, 658) + low // 2)
                     + pulse(i, 1464, 1650, 48, tone(i - 1464, 313) + low // 2))
        elif name == "pickup":
            value = (pulse(i, 0, 1540, 125, tone(i, 660) + tone(i, 1320) // 4)
                     + pulse(i, 1536, 2520, 120, tone(i - 1536, 990) + tone(i - 1536, 1980) // 5))
        elif name == "stairs":
            sole += (low - sole) // 12
            value = stone_treads(i, noise, low, sole)
        else:
            # A short noisy contact over a low resonant body, without a pitched reward tail.
            value = (pulse(i, 0, 570, 25, noise // 3)
                     + pulse(i, 0, 2520, 75, tone(i, 119) + low // 2))
        pcm.extend(struct.pack("<h", value))
    out = io.BytesIO()
    with wave.open(out, "wb") as wav:
        wav.setparams((1, 2, RATE, 0, "NONE", "not compressed"))
        wav.writeframes(pcm)
    return out.getvalue()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true", help="verify WAV bytes and NOTICE digests")
    check = parser.parse_args().check
    for cue in LENGTHS:
        path = AUDIO / (cue + ".wav")
        data = render(cue)
        digest = f"{hashlib.sha256(data).hexdigest()}  {path.name}"
        if check:
            if path.read_bytes() != data or digest not in (AUDIO / "NOTICE").read_text().splitlines():
                raise SystemExit(f"asset or NOTICE does not match the recipe: {path.name}")
        else:
            path.write_bytes(data)
        print(digest)


if __name__ == "__main__":
    main()
