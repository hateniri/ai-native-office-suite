"""Exercise the review gate as invoked by the release operator."""

import hashlib
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parents[2]
COMMIT = "a" * 40


class GateTest(unittest.TestCase):
    def setUp(self):
        temp = tempfile.TemporaryDirectory()
        self.addCleanup(temp.cleanup)
        self.review = Path(temp.name) / "review.md"
        self.sums = Path(temp.name) / "SHA256SUMS.txt"
        content = b"0" * 64 + b"  example.exe\r\n"
        self.sums.write_bytes(content)
        digest = hashlib.sha256(content).hexdigest()
        self.ok = f"# Review\nVERDICT: OK\nCOMMIT: {COMMIT}\nSUMS: {digest}\n"

    def check_gate(self, text, code=1, *, commit=COMMIT, review=None):
        if text is not None:
            self.review.write_text(text, encoding="utf-8")
        result = subprocess.run(
            [
                sys.executable, ROOT / "tools/gate.py",
                review or self.review, commit, self.sums,
            ],
            capture_output=True,
        )
        self.assertEqual(result.returncode, code, result.stderr)
        if code:
            self.assertTrue(result.stderr.strip())
            self.assertNotIn(b"Traceback", result.stderr)

    def test_ok(self):
        self.check_gate(self.ok, 0)

    def test_ng(self):
        self.check_gate(self.ok.replace("OK", "NG"))

    def test_conflicting_verdicts(self):
        self.check_gate(self.ok + "VERDICT: NG\n")

    def test_conditional_ok(self):
        self.check_gate(self.ok.replace("OK", "OK（条件付き）"))

    def test_other_commit(self):
        self.check_gate(self.ok, commit="f" * 40)

    def test_other_sums(self):
        self.sums.write_bytes(self.sums.read_bytes().replace(b"\r\n", b"\n"))
        self.check_gate(self.ok)

    def test_empty(self):
        self.check_gate("")

    def test_missing_review(self):
        self.check_gate(None)

    def test_duplicate_line(self):
        for line in self.ok.splitlines()[1:]:
            with self.subTest(line=line):
                self.check_gate(self.ok + line + "\n")

    def test_real_batch113_ng(self):
        path = ROOT / "docs/REVIEW_BATCH113.md"
        self.assertTrue(path.is_file())
        self.check_gate(None, review=path)

    def test_invalid_expected_commit_even_if_identical(self):
        for value in ("deadbeef", "g" * 40):
            with self.subTest(value=value):
                self.check_gate(self.ok.replace(COMMIT, value), commit=value)

    def test_missing_sums_file(self):
        self.sums.unlink()
        self.check_gate(self.ok)

    def test_malformed_records(self):
        for line in self.ok.splitlines()[1:]:
            for replacement in ("", " " + line, line + " ", line.replace(": ", ":")):
                with self.subTest(line=line, replacement=replacement):
                    self.check_gate(self.ok.replace(line, replacement))
        self.check_gate(self.ok + "  VERDICT:NG\n")
        self.check_gate(self.ok + "verdict: NG\n")


if __name__ == "__main__":
    unittest.main()
