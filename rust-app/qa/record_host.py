#!/usr/bin/env python3
"""Record one real host Cargo unit/integration test invocation against clean HEAD."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import subprocess
import tempfile
import sys

from parity import git, PKG

SUMMARY = re.compile(r"^test result: ok\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; (\d+) filtered out")
CASE = re.compile(r"^test (.+) \.\.\. ok$")
TARGET = re.compile(r"^\s*Running (?:unittests )?(\S+) \(")


def parse_cargo(log):
    counts = []
    cases = []
    target = None
    for line in log.splitlines():
        if found := TARGET.match(line):
            target = found[1]
        if found := SUMMARY.match(line):
            counts.append(tuple(map(int, found.groups())))
        if found := CASE.match(line):
            if target is None:
                raise ValueError("host test case cannot be attributed to a target")
            cases.append(f"{target}/{found[1]}")
    if not counts or any(sum(row[1:]) for row in counts):
        raise ValueError("host suite had missing summaries, failures, skips, measured or filtered cases")
    if not cases or len(cases) != sum(row[0] for row in counts) or len(cases) != len(set(cases)):
        raise ValueError("host case IDs are missing, ambiguous or do not match passing totals")
    return cases


def clean(repo):
    if git(repo, "status", "--porcelain=v1", "--untracked-files=all"):
        raise ValueError("commit the complete candidate before recording; checkout must be clean")
    return (
        git(repo, "rev-parse", "HEAD").decode().strip(),
        git(repo, "rev-parse", "HEAD^{tree}").decode().strip(),
    )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--repo", type=Path, default=Path("."))
    parser.add_argument("--manifest", default="rust-app/Cargo.toml")
    parser.add_argument("--android-package", required=True)
    parser.add_argument("--out", required=True, type=Path)
    parser.add_argument("--reviewer", required=True, help="Reviewing operator, not a device identifier")
    ns = parser.parse_args()
    repo, out = ns.repo.resolve(), ns.out.resolve()
    if out == repo or out.is_relative_to(repo):
        parser.error("receipt directory must be outside the Git checkout")
    if not re.fullmatch(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*){2,}", ns.android_package) or ns.android_package == PKG:
        parser.error("supply the separate development Android package")
    manifest = (repo / ns.manifest).resolve()
    if not manifest.is_relative_to(repo / "rust-app"):
        parser.error("manifest must be inside rust-app")
    commit, tree = clean(repo)
    out.mkdir(parents=True, exist_ok=True)
    artifact, receipt = out / "cargo-host.log", out / "cargo-host.json"
    if artifact.exists() or receipt.exists():
        parser.error("refusing to overwrite evidence; choose a new --out")
    options = ("cargo", "test", "--manifest-path", str(manifest), "--locked", "--offline",
               "--workspace", "--lib", "--tests", "--color", "never")
    with tempfile.TemporaryDirectory(prefix="cu-rust-host-target-") as target, artifact.open("xb") as stream:
        proc = subprocess.run(
            options, cwd=repo, env={**os.environ, "CARGO_TARGET_DIR": target},
            stdout=stream, stderr=subprocess.STDOUT, check=False,
        )
    if proc.returncode:
        raise ValueError(f"host Cargo failed ({proc.returncode}); retained {artifact.name}, emitted no receipt")
    if clean(repo) != (commit, tree):
        raise ValueError("candidate identity changed during tests")
    cases = parse_cargo(artifact.read_text(encoding="utf-8"))
    with artifact.open("rb") as stream:
        digest = hashlib.file_digest(stream, "sha256").hexdigest()
    report = dict(
        commit=commit, tree=tree, package=ns.android_package, scope="host",
        reviewer=ns.reviewer, run="offline Cargo workspace unit and integration tests",
        check_ids=cases, passed=len(cases), failed=0, skipped=0,
        artifact={"name": artifact.name, "sha256": digest},
        note="Host Rust checks only. Android package is a routing identifier, not APK evidence.",
    )
    with receipt.open("x", encoding="utf-8") as stream:
        json.dump(report, stream, indent=2)
        stream.write("\n")
    print(f"Recorded {len(cases)} host test passes in {receipt}")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, subprocess.CalledProcessError) as error:
        print(f"No passing host receipt: {error}", file=sys.stderr)
        sys.exit(1)
