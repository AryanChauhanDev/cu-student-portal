"""Independent fresh-clone and unchanged-release-input checks."""
import json
from pathlib import Path
import os
import subprocess
import sys
import tempfile
import unittest
from unittest.mock import patch

# A verification command must not dirty the checkout it is checking.
sys.dont_write_bytecode = True

from release_source_parity import audit, git_tree, inputs_sha256

REPO = Path(__file__).resolve().parents[2]
GIT = {
    **os.environ, "GIT_CONFIG_NOSYSTEM": "1", "GIT_CONFIG_GLOBAL": "/dev/null",
    "GIT_AUTHOR_NAME":"Parity fixture", "GIT_AUTHOR_EMAIL":"fixture@invalid.example",
    "GIT_COMMITTER_NAME":"Parity fixture", "GIT_COMMITTER_EMAIL":"fixture@invalid.example",
}


class ReleaseSourceTests(unittest.TestCase):
    def run_git(self, repo, *args):
        return subprocess.check_output(("git","-C",str(repo),*args),env=GIT,stderr=subprocess.PIPE)

    def clone(self, root, revision=None):
        if revision is None:
            revision = self.run_git(REPO,"rev-parse","HEAD").decode().strip()
        repo = root / "candidate"
        self.run_git(root, "clone", "--quiet", "--shared", "--no-hardlinks", REPO.as_posix(), repo.as_posix())
        self.run_git(repo,"checkout","--quiet","--detach",revision)
        self.assertEqual(self.run_git(repo,"rev-parse","HEAD").decode().strip(),revision)
        for old in ("0e35bf795e24416eb77d512dcafcce77ce43aada","26dfb28c1545b1aed58dcb4274eaf373dc52ce3d"):
            with self.assertRaises(subprocess.CalledProcessError):
                self.run_git(repo,"rev-parse","--verify",old+"^{commit}")
        return repo

    def test_remote_source_accepts_fresh_clone_without_unpublished_history(self):
        with tempfile.TemporaryDirectory() as tmp:
            result = audit(self.clone(Path(tmp)))
            self.assertEqual(result["legacy_unchanged_paths"], 79)
            self.assertEqual(result["legacy_documentation_updated_paths"], ["README.md"])
            self.assertEqual(result["baseline_named_methods"], 81)
            self.assertEqual(result["obligations"], 32)
            self.assertEqual(result["source_dispositions"], {
                "implemented_connected": 11,
                "connected_with_bounded_difference": 16,
                "device_evidence_only": 3,
                "deliberate_difference": 2,
            })
            self.assertEqual(set(result["deliberate_product_differences"]),
                             {"optional_saved_password", "backup_roundtrip"})
            self.assertTrue({"current_page_review", "profile_home", "attendance_subjects",
                             "forecast", "module_id_card", "offline_storage"}
                            .issubset(result["bounded_product_differences"]))
            self.assertFalse(result["acceptance"])
            self.assertFalse(result["physical_android_accepted"])
            self.assertFalse(result["live_cuims_accepted"])

    def test_both_public_entrypoints_report_exact_clean_clone_not_stale_snapshot(self):
        revision = self.run_git(REPO,"rev-parse","HEAD").decode().strip()
        with tempfile.TemporaryDirectory() as tmp:
            repo = self.clone(Path(tmp), revision)
            env = dict(GIT)
            env.pop("PYTHONDONTWRITEBYTECODE", None)
            for filename in ("verify_final_code_parity.py", "verify_independent_inventory.py", "release_source_parity.py"):
                with self.subTest(filename=filename):
                    command = (sys.executable, str(repo/"rust-app/qa"/filename))
                    current = subprocess.run(command,cwd=repo,env=env,
                                             text=True,capture_output=True,check=True)
                    result = json.loads(current.stdout)
                    self.assertEqual(current.stderr,"")
                    self.assertEqual(result["candidate"],revision)
                    self.assertEqual(result["obligations"],32)
                    self.assertFalse(result["acceptance"])
                    self.assertFalse((repo/"rust-app/qa/__pycache__").exists())

    def test_committed_runtime_change_and_dirty_file_are_rejected(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = self.clone(Path(tmp))
            src = repo/"rust-app/src/academics.rs"
            with src.open("a") as stream:
                stream.write("\n// synthetic negative source fixture\n")
            with self.assertRaisesRegex(ValueError, "clean checkout"):
                audit(repo)
            self.run_git(repo,"add",src.relative_to(repo).as_posix())
            self.run_git(repo,"commit","--quiet","-m","Synthetic negative fixture")
            with self.assertRaisesRegex(ValueError, "release input inventory mismatch"):
                audit(repo)

    def test_marks_fixture_stays_a_locked_input(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = self.clone(Path(tmp))
            source = "rust-app/qa/offline-session-jni/MainActivity.java"
            with (repo/source).open("a") as stream:
                stream.write("\n// synthetic tampered Marks fixture\n")
            self.run_git(repo,"add",source)
            self.run_git(repo,"commit","--quiet","-m","Synthetic tampered QA fixture")
            with self.assertRaisesRegex(ValueError, "release input inventory mismatch"):
                audit(repo)

    def test_public_entry_boundary_rejects_an_extra_portal_even_at_a_matching_input_digest(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = self.clone(Path(tmp))
            path = "rust-app/android/render.rs"
            p = repo/path
            source = p.read_text(encoding="utf-8")
            expected = 'href="/portal/students">Login with CUIMS</a>'
            extra = "<a href='/portal/uims'>Unexpected alternate portal</a>"
            self.assertIn(expected, source)
            p.write_text(source.replace(expected, expected + extra, 1), encoding="utf-8")
            self.run_git(repo, "add", path)
            self.run_git(repo, "commit", "--quiet", "-m", "Synthetic extra public action")
            head = self.run_git(repo, "rev-parse", "HEAD").decode().strip()
            digest, _ = inputs_sha256(git_tree(repo, head))
            # Even an exact digest does not treat unauthorized public entry as valid.
            with patch("release_source_parity.RELEASE_INPUT_SHA256", digest):
                with self.assertRaisesRegex(ValueError, "CUIMS-only public entry policy"):
                    audit(repo)

    def test_changed_legacy_file_rejected_even_if_rewrite_inputs_unchanged(self):
        with tempfile.TemporaryDirectory() as tmp:
            repo = self.clone(Path(tmp))
            src = repo/"README.md"
            with src.open("a") as stream:
                stream.write("\nSynthetic negative legacy fixture\n")
            self.run_git(repo,"add","README.md")
            self.run_git(repo,"commit","--quiet","-m","Synthetic legacy fixture")
            with self.assertRaisesRegex(ValueError, "legacy source paths, bytes, or modes differ"):
                audit(repo)


if __name__ == "__main__":
    unittest.main()
