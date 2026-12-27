"""Use tiny bundle files to test the job records and distribution CLI together."""

from contextlib import redirect_stdout
import hashlib
import io
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

ROOT = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(ROOT / "tools"))
import beta_dist
import desktop_package

COMMIT = "a" * 40
RUN_ID = "123456789"
JOBS = {
    "Windows": "x86_64-pc-windows-msvc",
    "Darwin": "aarch64-apple-darwin",
    "Linux": "x86_64-unknown-linux-gnu",
}


class DistributionTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.base = Path(temp.name)
        self.output = self.base / "dist"
        self.manifest = self.base / "dist.manifest.json"
        self.jobs = []
        env = {"GITHUB_SHA": COMMIT, "GITHUB_RUN_ID": RUN_ID}
        for system, host in JOBS.items():
            formats = desktop_package.FORMATS[system]
            bundle = self.base / "bundle" / system
            for kind in formats:
                (bundle / kind).mkdir(parents=True)
                name = "fixture" + desktop_package.EXTENSIONS[kind]
                (bundle / kind / name).write_bytes(kind.encode())
            folder = self.base / system
            with patch.dict(os.environ, env, clear=True), redirect_stdout(io.StringIO()):
                desktop_package.collect_packages(bundle, folder, host, formats)
            self.jobs.append(folder)

    def gather(self, *folders, commit=COMMIT, run_id=RUN_ID, code=1):
        result = subprocess.run(
            [
                sys.executable, ROOT / "tools/beta_dist.py", self.output,
                *(folders or self.jobs), "--commit", commit, "--run-id", run_id,
            ],
            capture_output=True,
        )
        self.assertEqual(result.returncode, code, result.stderr)
        if code:
            self.assertTrue(result.stderr.strip())
        self.assertEqual(list(self.base.glob(".partial-*")), [])
        return result

    def assert_unpublished(self):
        self.assertFalse(os.path.lexists(self.output))
        self.assertFalse(os.path.lexists(self.manifest))

    def test_job_records(self):
        config = desktop_package.DESKTOP / "tauri.conf.json"
        version = json.loads(config.read_bytes())["version"]
        for folder in self.jobs:
            for record in json.loads((folder / "packages.json").read_text()):
                self.assertEqual(record["version"], version)
                self.assertEqual(record["commit"], COMMIT)
                self.assertEqual(record["run_id"], RUN_ID)
        local = self.base / "local"
        with patch.dict(os.environ, {}, clear=True), redirect_stdout(io.StringIO()):
            desktop_package.collect_packages(
                self.base / "bundle/Linux", local, JOBS["Linux"], ("deb", "appimage")
            )
        for record in json.loads((local / "packages.json").read_text()):
            self.assertEqual(record["version"], version)
            self.assertEqual(record["commit"], "local")
            self.assertEqual(record["run_id"], "local")

    def test_incomplete_then_retry_and_protect_completed_distribution(self):
        self.gather(*self.jobs[:2])
        self.assert_unpublished()
        result = self.gather(code=0)
        manifest = json.loads(self.manifest.read_bytes())
        self.assertEqual(json.loads(result.stdout), manifest)
        self.assertEqual(manifest["commit"], COMMIT)
        self.assertEqual(manifest["actions_run"], RUN_ID)
        files = {p.name: p.read_bytes() for p in self.output.iterdir()}
        self.assertEqual(len(files), 5)
        self.assertEqual({o["name"] for o in manifest["objects"]}, set(files))
        for obj in manifest["objects"]:
            data = files[obj["name"]]
            self.assertEqual(obj["bytes"], len(data))
            self.assertEqual(obj["sha256"], hashlib.sha256(data).hexdigest())
        sums = "".join(
            f"{hashlib.sha256(files[name]).hexdigest()}  {name}\n"
            for name in sorted(files) if name != "SHA256SUMS.txt"
        )
        self.assertEqual((self.output / "SHA256SUMS.txt").read_text(), sums)
        self.gather()
        self.assertEqual({p.name: p.read_bytes() for p in self.output.iterdir()}, files)
        self.assertEqual(json.loads(self.manifest.read_bytes()), manifest)

    def test_unverified_cli_claims(self):
        self.gather(commit="deadbeef")
        self.assert_unpublished()
        self.gather(run_id="NOT-A-RUN")
        self.assert_unpublished()

    def test_each_field_required_on_last_package(self):
        path = self.jobs[-1] / "packages.json"
        original = path.read_bytes()
        for field in ("version", "commit", "run_id"):
            for value in ("wrong", None):
                with self.subTest(field=field, value=value):
                    records = json.loads(original)
                    if value is None:
                        del records[-1][field]
                    else:
                        records[-1][field] = value
                    path.write_text(json.dumps(records))
                    self.assertIn(field.encode(), self.gather().stderr)
                    self.assert_unpublished()

    def test_corrupt_or_missing_file(self):
        (package,) = self.jobs[-1].glob("*.AppImage")
        package.write_bytes(b"x" * package.stat().st_size)
        self.gather()
        self.assert_unpublished()
        package.unlink()
        self.gather()
        self.assert_unpublished()

    def test_existing_empty_directory_or_manifest_alone(self):
        self.output.mkdir()
        self.gather()
        self.assertEqual(list(self.output.iterdir()), [])
        self.assertFalse(self.manifest.exists())
        self.output.rmdir()
        self.manifest.write_bytes(b"keep")
        self.gather()
        self.assertEqual(self.manifest.read_bytes(), b"keep")
        self.assertFalse(self.output.exists())

    @unittest.skipIf(os.name == "nt", "creating symlinks may require privileges")
    def test_dangling_symlink_is_occupied(self):
        for name in (self.output, self.manifest):
            with self.subTest(path=name):
                name.symlink_to(self.base / "absent")
                self.gather()
                self.assertTrue(name.is_symlink())
                self.assertFalse(name.exists())
                name.unlink()
                self.assert_unpublished()

    def test_competing_manifest_created_during_assembly(self):
        assemble = beta_dist.assemble

        def race(staged, *args):
            self.assertEqual(staged.parent.parent, self.output.parent)
            self.assertTrue(staged.parent.name.startswith(".partial-"))
            data = assemble(staged, *args)
            self.manifest.write_bytes(b"winner")
            return data

        with patch.object(beta_dist, "assemble", race):
            with self.assertRaises(FileExistsError):
                beta_dist.gather(self.output, self.jobs, RUN_ID, COMMIT)
        self.assertEqual(self.manifest.read_bytes(), b"winner")
        self.assertFalse(self.output.exists())
        self.assertEqual(list(self.base.glob(".partial-*")), [])

    def test_rename_failure_cleans_only_this_attempt(self):
        other = self.base / ".partial-other"
        other.mkdir()
        (other / "marker").write_bytes(b"keep")
        with patch.object(Path, "rename", side_effect=OSError("rename failed")) as rename:
            with self.assertRaisesRegex(OSError, "rename failed"):
                beta_dist.gather(self.output, self.jobs, RUN_ID, COMMIT)
        rename.assert_called_once_with(self.output)
        self.assert_unpublished()
        self.assertEqual(list(self.base.glob(".partial-*")), [other])
        self.assertEqual((other / "marker").read_bytes(), b"keep")


if __name__ == "__main__":
    unittest.main()
