"""Pruebas de `package-release.py`: `python3 -m unittest scripts/test_package_release.py`."""
import hashlib
import importlib.util
import shutil
import subprocess
import tarfile
import tempfile
import unittest
import zipfile
from pathlib import Path

SCRIPT = Path(__file__).resolve().parent / "package-release.py"
spec = importlib.util.spec_from_file_location("package_release", SCRIPT)
module = importlib.util.module_from_spec(spec)
spec.loader.exec_module(module)


def run(*args):
    return subprocess.run(["python3", str(SCRIPT), *map(str, args)], capture_output=True, text=True)


class PackageRelease(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.root = self.dir / "root"
        self.root.mkdir()
        (self.root / "Cargo.toml").write_text(
            '[workspace]\nmembers = []\n\n[workspace.package]\nversion = "1.2.3"\nedition = "2024"\n\n'
            '[workspace.lints.rust]\nversion = "9.9.9"\n'
        )
        (self.root / "README.md").write_text("readme\n")
        (self.root / "LICENSE").write_text("MIT\n")
        self.binary = self.dir / "debtscope"
        self.binary.write_bytes(b"\x7fELF-fake")
        self.out = self.dir / "dist"

    def tearDown(self):
        shutil.rmtree(self.dir)

    def package(self, tag="v1.2.3", target="x86_64-unknown-linux-gnu", binary=None):
        return run(tag, target, binary or self.binary, "--out", self.out, "--root", self.root)

    def test_req_20_a_tar_gz_has_the_binary_readme_and_license(self):
        result = self.package()
        self.assertEqual(result.returncode, 0, result.stderr)
        archive = self.out / "debtscope-v1.2.3-x86_64-unknown-linux-gnu.tar.gz"
        self.assertEqual(Path(result.stdout.strip()), archive)
        with tarfile.open(archive) as tar:
            names = sorted(tar.getnames())
            folder = "debtscope-v1.2.3-x86_64-unknown-linux-gnu"
            self.assertEqual(names, [f"{folder}/LICENSE", f"{folder}/README.md", f"{folder}/debtscope"])
            self.assertEqual(tar.getmember(f"{folder}/debtscope").mode, 0o755)
            self.assertEqual(tar.extractfile(f"{folder}/debtscope").read(), b"\x7fELF-fake")

    def test_req_20_the_sha256_file_is_in_the_shasum_format(self):
        self.package()
        archive = self.out / "debtscope-v1.2.3-x86_64-unknown-linux-gnu.tar.gz"
        line = (self.out / (archive.name + ".sha256")).read_text()
        digest = hashlib.sha256(archive.read_bytes()).hexdigest()
        self.assertEqual(line, f"{digest}  {archive.name}\n")
        if shutil.which("shasum"):
            check = subprocess.run(["shasum", "-a", "256", "-c", archive.name + ".sha256"], cwd=self.out, capture_output=True, text=True)
            self.assertEqual(check.returncode, 0, check.stdout + check.stderr)

    def test_req_20_windows_gets_a_zip_with_an_exe(self):
        result = self.package(target="x86_64-pc-windows-msvc")
        self.assertEqual(result.returncode, 0, result.stderr)
        archive = self.out / "debtscope-v1.2.3-x86_64-pc-windows-msvc.zip"
        with zipfile.ZipFile(archive) as zf:
            self.assertIn("debtscope-v1.2.3-x86_64-pc-windows-msvc/debtscope.exe", zf.namelist())
            self.assertEqual(len(zf.namelist()), 3)
        self.assertTrue((self.out / (archive.name + ".sha256")).is_file())

    def test_req_20_a_tag_that_does_not_match_cargo_toml_is_rejected(self):
        result = self.package(tag="v1.2.4")
        self.assertEqual(result.returncode, 1)
        self.assertIn("no coincide", result.stderr)
        self.assertFalse(self.out.exists() and any(self.out.iterdir()))

    def test_req_20_the_version_comes_from_workspace_package_only(self):
        self.assertEqual(module.workspace_version(self.root), "1.2.3")
        self.assertEqual(self.package(tag="v9.9.9").returncode, 1)

    def test_req_20_malformed_tags_and_targets_are_rejected(self):
        for tag in ["1.2.3", "v1.2", "v1.2.3/../x", "latest", "v1.2.3\n"]:
            self.assertEqual(self.package(tag=tag).returncode, 1, tag)
        for target in ["../evil", "a/b", "", ".hidden", "a b", "x\n"]:
            self.assertEqual(self.package(target=target).returncode, 1, repr(target))

    def test_req_20_a_missing_binary_or_license_is_an_error(self):
        self.assertEqual(self.package(binary=self.dir / "nope").returncode, 1)
        (self.root / "LICENSE").unlink()
        result = self.package()
        self.assertEqual(result.returncode, 1)
        self.assertIn("LICENSE", result.stderr)

    def test_req_20_the_archive_is_reproducible(self):
        self.package()
        archive = self.out / "debtscope-v1.2.3-x86_64-unknown-linux-gnu.tar.gz"
        first = archive.read_bytes()
        archive.unlink()
        self.package()
        self.assertEqual(first, archive.read_bytes())


if __name__ == "__main__":
    unittest.main()
