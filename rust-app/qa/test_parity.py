import hashlib
import json
from pathlib import Path
import tempfile
import unittest

from parity import PIN, QA, audit, json_file, receipt_index, template, unique_object, validate_path
from record_host import parse_cargo

CANDIDATE = {"commit": "a" * 40, "tree": "b" * 40, "package": "com.aryan.custudentportal.rustdev"}
PASS_LOG = """     Running unittests src/lib.rs (/temp/tests)
running 1 test
test academics::tests::retains_genuine_zero ... ok
test result: ok. 1 passed; 0 failed; 0 ignored; 0 measured; 0 filtered out; finished in 0.01s
"""


class GateTests(unittest.TestCase):
    def test_obligations_and_evidence_template_have_one_exact_baseline(self):
        baseline, features = json_file(QA / "baseline.json"), json_file(QA / "features.json")
        self.assertEqual(baseline["baseline"], PIN)
        self.assertEqual(len(features), 32)
        self.assertEqual(len({row["id"] for row in features}), 32)
        mapping = template(baseline, features)
        self.assertEqual(set(mapping), {"baseline", "candidate", "files", "source_test_cases", "features"})
        self.assertEqual(len(mapping["files"]), 80)
        self.assertEqual(len(mapping["source_test_cases"]), 81)
        mapping["baseline"] = "a" * 40
        with self.assertRaisesRegex(ValueError, "exact bd6bf45"):
            audit(None, baseline, features, mapping, [], {"host"})

    def test_host_parser_requires_real_target_named_cases(self):
        self.assertEqual(parse_cargo(PASS_LOG), ["src/lib.rs/academics::tests::retains_genuine_zero"])
        for bad in (
            PASS_LOG.replace("0 ignored", "1 ignored"),
            PASS_LOG.replace("0 filtered out", "1 filtered out"),
            PASS_LOG.replace("1 passed", "2 passed"),
            PASS_LOG.replace(" ... ok", " ... ignored"),
            "\n".join(PASS_LOG.splitlines()[1:]),
            PASS_LOG + PASS_LOG,
            "",
        ):
            with self.subTest(bad=bad), self.assertRaises(ValueError):
                parse_cargo(bad)

    def test_reference_is_a_regular_rust_tracked_file(self):
        valid = ("100644", "blob", "c" * 40)
        link = ("120000", "blob", "d" * 40)
        tree = {"rust-app/src/lib.rs": valid, "rust-app/link": link, "app/src/Main.kt": valid}
        self.assertTrue(validate_path("rust-app/src/lib.rs", tree))
        for name in ("rust-app/link", "app/src/Main.kt", "rust-app/../app/src/Main.kt", "/etc/passwd"):
            self.assertFalse(validate_path(name, tree))

    def test_duplicate_json_key_rejected(self):
        with self.assertRaises(ValueError):
            unique_object([("commit", "1"), ("commit", "2")])

    def test_receipt_binding_rejects_skip_digest_stale_candidate_and_duplicate(self):
        with tempfile.TemporaryDirectory() as folder:
            root = Path(folder)
            report, log = root / "receipt.json", root / "cargo.log"
            log.write_text(PASS_LOG)
            original = {
                **CANDIDATE, "scope": "host", "reviewer": "qa", "run": "fixture",
                "passed": 1, "failed": 0, "skipped": 0,
                "check_ids": ["src/lib.rs/academics::tests::retains_genuine_zero"],
                "artifact": {"name": log.name, "sha256": hashlib.sha256(log.read_bytes()).hexdigest()},
            }
            report.write_text(json.dumps(original))
            issues = []
            self.assertEqual(
                receipt_index([report], CANDIDATE, issues),
                {"host:src/lib.rs/academics::tests::retains_genuine_zero": "host"},
            )
            self.assertEqual(issues, [])
            receipt_index([report, report], CANDIDATE, issues)
            self.assertTrue(any("duplicate evidence" in issue for issue in issues))
            for patch in [
                {"commit": "d" * 40}, {"skipped": 1}, {"passed": True},
                {"artifact": {"name": log.name, "sha256": "0" * 64}},
                {"artifact": {"name": "../cargo.log", "sha256": "0" * 64}},
            ]:
                with self.subTest(patch=patch):
                    issues = []
                    report.write_text(json.dumps({**original, **patch}))
                    self.assertEqual(receipt_index([report], CANDIDATE, issues), {})
                    self.assertEqual(len(issues), 1)


if __name__ == "__main__":
    unittest.main()
