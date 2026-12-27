"""Verify release assets without extracting untrusted archive paths."""
import hashlib
from pathlib import Path
import sys
import tarfile
import zipfile

ARCHIVES = {"macos": "zant-macos-arm64.tar.gz", "windows": "zant-windows-x64.zip"}
INSTALLERS = ("install.sh", "install.ps1")
ROOT = Path(__file__).resolve().parents[2]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def check_archive(path, platform, version, commit):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for block in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(block)
    checksum = path.with_name(path.name + ".sha256").read_text(encoding="ascii").strip()
    require(digest.hexdigest() == checksum, f"SHA-256 mismatch for {path.name}")
    windows = platform == "windows"
    with zipfile.ZipFile(path) if windows else tarfile.open(path, "r:gz") as archive:
        def read(name):
            if windows:
                return archive.read(name)
            return archive.extractfile(name).read()

        native = "zant-ui/third_party/zant-native-prebuilt/"
        binary = "bin/zant.exe" if windows else "bin/zant"
        library = native + ("zant_native.lib" if windows else "libzant_native.a")
        for name in [binary, library]:
            size = archive.getinfo(name).file_size if windows else archive.getmember(name).size
            require(size > 0, f"empty {name}")
        metadata = read(native + "metadata.txt").decode().splitlines()
        require(f"source_commit={commit}" in metadata, f"wrong commit in {path.name}")
        require(f"platform={platform}" in metadata, f"wrong platform in {path.name}")
        require(read("zant-ui/.zant-version").decode().strip() == version, "version mismatch")
        require(read("zant-ui/Cargo.lock").splitlines() == (ROOT / "Cargo.lock").read_bytes().splitlines(),
                "workspace lockfile mismatch")


def verify(directory, version, commit, platform=None):
    selected = ARCHIVES if platform is None else {platform: ARCHIVES[platform]}
    names = {name + suffix for name in selected.values() for suffix in ("", ".sha256")}
    if platform is None:
        names.update((*INSTALLERS, "version.txt"))
    actual = {p.name for p in directory.iterdir()}
    require(actual == names, f"missing {names - actual}, unexpected {actual - names}")
    for name in names:
        path = directory / name
        require(path.is_file() and not path.is_symlink() and path.stat().st_size, f"invalid {name}")
    if platform is None:
        require((directory / "version.txt").read_text().strip() == version, "wrong version.txt")
        for name in INSTALLERS:
            require((directory / name).read_bytes() == (ROOT / name).read_bytes(), f"wrong {name}")
    for target, name in selected.items():
        check_archive(directory / name, target, version, commit)
    print(f"Verified {len(names)} assets for {version} at {commit}")


if __name__ == "__main__":
    verify(Path(sys.argv[1]), *sys.argv[2:])
