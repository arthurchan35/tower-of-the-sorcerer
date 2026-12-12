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
LENGTHS = {"unlock": 132, "pickup": 171, "melee": 108, "stairs": 154}  # milliseconds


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


def render(name):
    pcm, seed, low = bytearray(), 0x70A5, 0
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
            # A pair of hollow tread taps. Offset the quieter second contact;
            # its shorter, lower resonance settles without a musical tail.
            # Leave the decoder's initial buffer quiet so both taps keep their
            # pitch when a higher-rate playback device starts this mono clip.
            first = i - 528
            second = first - 1512
            value = (pulse(first, 0, 1512, 42, tone(first, 208) + tone(first, 571) // 3 + low // 3)
                     + pulse(second, 0, 1656, 55, (tone(second, 166) + tone(second, 433) // 3 + low // 4) * 3 // 4))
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
