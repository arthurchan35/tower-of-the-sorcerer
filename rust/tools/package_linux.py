#!/usr/bin/env python3
"""Build a local Linux x86-64 playtest archive (Python 3.11+, Git, Rust, binutils)."""

import argparse
import gzip
import hashlib
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import tempfile
import tomllib

GAME = "tower_of_the_sorcerer"
TARGET = "x86_64-unknown-linux-gnu"
ROOT = "tower-of-the-sorcerer"
RUST = Path(__file__).resolve().parents[1]


def command(*args, cwd=RUST):
    return subprocess.check_output(args, cwd=cwd, text=True).strip()


def sha256(path):
    with path.open("rb") as file:
        return hashlib.file_digest(file, "sha256").hexdigest()


def asset_inputs(assets):
    # Ship only atlas-named art, the authored cues and their notices.
    if assets.is_symlink() or any((assets / d).is_symlink() for d in ("sprites", "audio")):
        raise ValueError("asset directory is a symbolic link")
    sheets = json.loads((assets / "data/sprite_atlas.json").read_bytes())["sheets"]
    if not isinstance(sheets, dict) or not sheets:
        raise ValueError("sprite atlas has no named sheets")
    for name in sorted(sheets):
        if not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9_.-]*\.png", name):
            raise ValueError(f"invalid sprite filename in atlas: {name!r}")
    files = {}
    for name in [*sorted(sheets), "NOTICE"]:
        path = assets / "sprites" / name
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"missing or non-regular sprite asset: {path}")
        files[f"assets/sprites/{name}"] = path
    for name in ("unlock.wav", "pickup.wav", "melee.wav", "stairs.wav", "NOTICE"):
        path = assets / "audio" / name
        if not path.is_file() or path.is_symlink():
            raise ValueError(f"missing or non-regular audio asset: {path}")
        files[f"assets/audio/{name}"] = path
    attestations = set(files["assets/audio/NOTICE"].read_text(encoding="utf-8").splitlines())
    for name, path in files.items():
        if name.endswith(".wav") and f"{sha256(path)}  {path.name}" not in attestations:
            raise ValueError(f"audio asset digest differs from NOTICE: {path.name}")
    return files


def release_binary():
    pin = tomllib.loads((RUST / "rust-toolchain.toml").read_text())["toolchain"]["channel"]
    toolchain = ("rustup", "run", pin)
    rustc = command(*toolchain, "rustc", "-vV")
    if f"release: {pin}" not in rustc.splitlines() or f"host: {TARGET}" not in rustc.splitlines():
        raise ValueError(f"requires pinned rustc {pin} on {TARGET}")
    # Let Cargo select the real output, including when CARGO_TARGET_DIR is external.
    output = command(*toolchain, "cargo", "build", "--locked", "--release", "--no-default-features",
                     "--bin", GAME, "--message-format=json-render-diagnostics")
    for line in output.splitlines():
        artifact = json.loads(line)
        if (artifact.get("reason") == "compiler-artifact" and artifact.get("executable")
                and artifact["target"]["name"] == GAME and artifact["target"]["kind"] == ["bin"]
                and Path(artifact["manifest_path"]) == RUST / "Cargo.toml"):
            p = artifact["profile"]
            if artifact["features"] or p["test"] or p["debug_assertions"] or p["opt_level"] != "3":
                raise ValueError("expected a normal optimized release without features")
            exe = Path(artifact["executable"])
            info = subprocess.check_output(["readelf", "-hlW", exe], text=True,
                                           env={**os.environ, "LC_ALL": "C"})
            if ("Advanced Micro Devices X86-64" not in info or "ELF64" not in info
                    or "ld-linux-x86-64.so.2]" not in info):
                raise ValueError(f"expected an x86-64 GNU/Linux dynamic executable: {exe}")
            return exe, rustc.splitlines()[0]
    raise ValueError("Cargo did not report the game's release executable")


def archive(stage, out, epoch):
    # Build from sorted relative paths. Do not leak the host user, temp directory or times.
    with out.open("wb") as raw, gzip.GzipFile(filename="", fileobj=raw, mode="wb",
                                              compresslevel=6, mtime=0) as gz:
        with tarfile.open(fileobj=gz, mode="w|", format=tarfile.USTAR_FORMAT) as tar:
            for path in [stage, *sorted(stage.rglob("*"))]:
                relative = path.relative_to(stage)
                info = tarfile.TarInfo(str(Path(ROOT) / relative))
                info.mtime = epoch
                if path.is_dir():
                    info.type, info.mode = tarfile.DIRTYPE, 0o755
                    tar.addfile(info)
                else:
                    info.mode = 0o755 if relative == Path(GAME) else 0o644
                    info.size = path.stat().st_size
                    with path.open("rb") as data:
                        tar.addfile(info, data)


def package(out, exe, assets, build_info, epoch):
    checksum = out.with_name(out.name + ".sha256")
    with tempfile.TemporaryDirectory(prefix=".tower-playtest-", dir=out.parent) as temp:
        work = Path(temp)
        stage = work / "payload"
        for name, src in {GAME: exe, **assets}.items():
            (stage / name).parent.mkdir(parents=True, exist_ok=True)
            shutil.copyfile(src, stage / name)
        (stage / "BUILD.txt").write_text(build_info, encoding="utf-8")
        entries = sorted(p for p in stage.rglob("*") if p.is_file())
        (stage / "SHA256SUMS").write_text("".join(
            f"{sha256(p)}  {p.relative_to(stage)}\n" for p in entries), encoding="utf-8")
        blob = work / "archive"
        archive(stage, blob, epoch)
        blob.chmod(0o600)  # A local playtest may be staged in a shared /tmp.
        digest = f"{sha256(blob)}  {out.name}\n"
        sidecar = work / "checksum"
        sidecar.write_text(digest, encoding="utf-8")
        sidecar.chmod(0o600)
        # No-clobber even if two builds race; the archive appears only after it is complete.
        os.link(sidecar, checksum)
        try:
            os.link(blob, out)
        except OSError:
            if checksum.exists() and checksum.samefile(sidecar):
                checksum.unlink()
            raise
    return digest


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path, help="new .tar.gz file in an existing directory")
    out = parser.parse_args().archive.absolute()
    if not out.name.endswith(".tar.gz") or any(c in out.name for c in "\n\r\\"):
        raise ValueError("use a .tar.gz filename without newlines or backslashes")
    if not out.parent.is_dir():
        raise ValueError(f"output directory not found: {out.parent}")
    for destination in (out, out.with_name(out.name + ".sha256")):
        if os.path.lexists(destination):
            raise FileExistsError(f"refusing to replace {destination}")

    assets = asset_inputs(RUST / "assets")
    if command("git", "status", "--porcelain", "--untracked-files=all"):
        raise ValueError("use a clean checkout and place output outside it (or in rust/target)")
    rev = command("git", "rev-parse", "HEAD")
    epoch = int(command("git", "show", "-s", "--format=%ct", rev))
    exe, rustc = release_binary()
    if (command("git", "rev-parse", "HEAD") != rev
            or command("git", "status", "--porcelain", "--untracked-files=all")):
        raise ValueError("checkout changed during the build; rerun from a clean revision")
    build_info = (f"source={rev}\ncompiler={rustc}\ntarget={TARGET}\nprofile=release\n"
                  "features=none\npurpose=local playtest; see assets/sprites/NOTICE and assets/audio/NOTICE\n")
    print(package(out, exe, assets, build_info, epoch), end="")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        sys.exit(str(error))
