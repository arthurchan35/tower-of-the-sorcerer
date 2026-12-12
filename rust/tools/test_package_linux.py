import json
from pathlib import Path
import tarfile
import tempfile
import unittest

from package_linux import GAME, ROOT, package, sha256, asset_inputs


class LocalPlaytest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.root = Path(temp.name)
        (self.root / "data").mkdir()
        (self.root / "sprites").mkdir()
        self.atlas = self.root / "data/sprite_atlas.json"
        self.atlas.write_text(json.dumps({"sheets": {"Hero.png": {}}}))
        for name in ("Hero.png", "unused.png", "NOTICE"):
            (self.root / "sprites" / name).write_bytes(name.encode())
        (self.root / "audio").mkdir()
        for name in ("unlock.wav", "pickup.wav", "melee.wav", "stairs.wav", "other.wav", "NOTICE"):
            (self.root / "audio" / name).write_bytes(name.encode())
        self.audio_notice = "".join(
            f"{sha256(self.root / 'audio' / name)}  {name}\n"
            for name in ("unlock.wav", "pickup.wav", "melee.wav", "stairs.wav"))
        (self.root / "audio/NOTICE").write_text(self.audio_notice)
        self.exe = self.root / "program"
        self.exe.write_bytes(b"test fixture")

    def pack(self, name):
        dest = self.root / name
        package(dest, self.exe, asset_inputs(self.root), "test build\n", 42)
        return dest

    def test_exact_payload_and_repeatable_archive(self):
        first = self.pack("first.tar.gz")
        second = self.pack("two words.tar.gz")
        self.assertEqual(first.read_bytes(), second.read_bytes())
        checksum = second.with_name(second.name + ".sha256")
        self.assertEqual(checksum.read_text(), f"{sha256(second)}  {second.name}\n")
        self.assertEqual((second.stat().st_mode & 0o777, checksum.stat().st_mode & 0o777),
                         (0o600, 0o600))
        with tarfile.open(first) as tar:
            files = {m.name.removeprefix(ROOT + "/"): m for m in tar if m.isfile()}
            self.assertEqual(set(files), {GAME, "assets/sprites/Hero.png",
                                          "assets/sprites/NOTICE", "assets/audio/unlock.wav",
                                          "assets/audio/pickup.wav", "assets/audio/melee.wav",
                                          "assets/audio/stairs.wav",
                                          "assets/audio/NOTICE", "BUILD.txt", "SHA256SUMS"})
            for name, member in files.items():
                self.assertEqual((member.mode, member.uid, member.gid, member.mtime),
                                 (0o755 if name == GAME else 0o644, 0, 0, 42))
            self.assertEqual(tar.extractfile(files["assets/sprites/NOTICE"]).read(), b"NOTICE")

    def test_never_clobbers_an_existing_output(self):
        dest = self.pack("first.tar.gz")
        before = dest.read_bytes()
        with self.assertRaises(FileExistsError):
            self.pack(dest.name)
        self.assertEqual(dest.read_bytes(), before)
        # A concurrent archive without a sidecar must not leave a partial new pair, either.
        checksum = dest.with_name(dest.name + ".sha256")
        checksum.unlink()
        with self.assertRaises(FileExistsError):
            self.pack(dest.name)
        self.assertFalse(checksum.exists())
        self.assertEqual(dest.read_bytes(), before)

    def test_requires_every_named_sheet_and_notice(self):
        for name in ("Hero.png", "NOTICE"):
            with self.subTest(file=name):
                path = self.root / "sprites" / name
                path.unlink()
                with self.assertRaisesRegex(ValueError, name):
                    asset_inputs(self.root)
                path.write_bytes(name.encode())

    def test_requires_regular_audio_files_and_notice(self):
        for name in ("unlock.wav", "pickup.wav", "melee.wav", "stairs.wav", "NOTICE"):
            with self.subTest(file=name):
                path = self.root / "audio" / name
                path.unlink()
                with self.assertRaisesRegex(ValueError, name):
                    asset_inputs(self.root)
                path.symlink_to(self.exe)
                with self.assertRaisesRegex(ValueError, name):
                    asset_inputs(self.root)
                path.unlink()
                path.write_bytes(name.encode())

    def test_rejects_mismatched_audio_digest(self):
        for name in ("unlock.wav", "pickup.wav", "melee.wav", "stairs.wav"):
            with self.subTest(file=name):
                path = self.root / "audio" / name
                original = path.read_bytes()
                path.write_bytes(b"altered")
                with self.assertRaisesRegex(ValueError, f"digest.*{name}"):
                    asset_inputs(self.root)
                path.write_bytes(original)

    def test_rejects_symlinked_audio_directory(self):
        audio = self.root / "audio"
        audio.rename(self.root / "elsewhere")
        audio.symlink_to(self.root / "elsewhere", target_is_directory=True)
        with self.assertRaisesRegex(ValueError, "symbolic link"):
            asset_inputs(self.root)

    def test_rejects_non_filename_atlas_keys(self):
        self.atlas.write_text('{"sheets":{"../Hero.png":{}}}')
        with self.assertRaisesRegex(ValueError, "invalid sprite filename"):
            asset_inputs(self.root)


if __name__ == "__main__":
    unittest.main()
