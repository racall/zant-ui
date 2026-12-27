"""Local acceptance tests for both packaging formats and interrupted drafts."""
import hashlib
import io
from pathlib import Path
import tarfile
import tempfile
import unittest
import zipfile

from manifest import ARCHIVES, INSTALLERS, ROOT, verify


class ManifestTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.assets = Path(temp.name)
        for name in INSTALLERS:
            (self.assets / name).write_bytes((ROOT / name).read_bytes())
        (self.assets / "version.txt").write_text("v1\n")

    def package(self, platform, commit="abc"):
        path = self.assets / ARCHIVES[platform]
        native = "zant-ui/third_party/zant-native-prebuilt/"
        mac = platform == "macos"
        files = {
            "bin/zant" if mac else "bin/zant.exe": b"cli",
            "zant-ui/Cargo.lock": (ROOT / "Cargo.lock").read_bytes(),
            "zant-ui/.zant-version": b"v1",
            native + ("libzant_native.a" if mac else "zant_native.lib"): b"native",
            native + "metadata.txt": f"platform={platform}\nsource_commit={commit}\n".encode(),
        }
        if mac:
            with tarfile.open(path, "w:gz") as archive:
                for name, data in files.items():
                    entry = tarfile.TarInfo(name)
                    entry.size = len(data)
                    archive.addfile(entry, io.BytesIO(data))
        else:
            with zipfile.ZipFile(path, "w") as archive:
                for name, data in files.items():
                    archive.writestr(name, data)
        path.with_name(path.name + ".sha256").write_text(hashlib.sha256(path.read_bytes()).hexdigest())
        return path

    def test_resume_requires_both_platforms_from_the_same_commit(self):
        mac = self.package("macos")
        original = mac.read_bytes()
        with self.assertRaisesRegex(ValueError, "missing"):
            verify(self.assets, "v1", "abc")
        self.package("windows", "old")
        with self.assertRaisesRegex(ValueError, "wrong commit"):
            verify(self.assets, "v1", "abc")
        self.package("windows")
        verify(self.assets, "v1", "abc")
        self.assertEqual(mac.read_bytes(), original)

    def test_corrupt_download_and_unexpected_assets_are_rejected(self):
        self.package("windows")
        self.package("macos").write_bytes(b"broken")
        with self.assertRaisesRegex(ValueError, "SHA-256"):
            verify(self.assets, "v1", "abc")
        (self.assets / "extra").touch()
        with self.assertRaisesRegex(ValueError, "unexpected"):
            verify(self.assets, "v1", "abc")


if __name__ == "__main__":
    unittest.main()
