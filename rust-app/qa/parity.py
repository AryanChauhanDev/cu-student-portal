#!/usr/bin/env python3
"""Offline parity traceability, not proof of Android/CUIMS functionality."""
import argparse
import collections
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import re
import subprocess
import sys

QA = Path(__file__).resolve().parent
PIN = "bd6bf45332a21a916d0a719953285b437ac0ba9e"
PKG = "com.aryan.custudentportal"
SCOPES = {"host", "browser", "android", "visual", "live", "decision"}
RUNTIME = {"build-config", "runtime-source", "storage-schema", "android-resource"}


def unique_object(items):
    result = {}
    for key, value in items:
        if key in result:
            raise ValueError(f"duplicate JSON key: {key}")
        result[key] = value
    return result


def json_file(path):
    return json.loads(
        Path(path).read_text(encoding="utf-8"), object_pairs_hook=unique_object,
        parse_constant=lambda token: (_ for _ in ()).throw(ValueError(f"invalid JSON constant: {token}")),
    )


def git(repo, *args):
    return subprocess.check_output(
        ("git", "-C", str(repo), *args),
        env={**os.environ, "GIT_OPTIONAL_LOCKS": "0"},
    )


def git_tree(repo, revision):
    paths = {}
    for entry in git(repo, "ls-tree", "-rz", revision).split(b"\0"):
        if not entry:
            continue
        meta, name = entry.split(b"\t", 1)
        mode, kind, oid = meta.decode().split()
        paths[name.decode()] = (mode, kind, oid)
    return paths


def exact_tree(repo, revision, recorded):
    if not isinstance(revision, str) or not re.fullmatch("[0-9a-f]{40}", revision):
        raise ValueError("expected an exact 40-digit Git source commit")
    commit = git(repo, "rev-parse", "--verify", f"{revision}^{{commit}}").decode().strip()
    actual = git(repo, "rev-parse", f"{commit}^{{tree}}").decode().strip()
    if commit != revision or actual != recorded:
        raise ValueError(f"source commit/tree mismatch for {revision}")
    return git_tree(repo, revision)


def verify_inventory(repo, baseline):
    actual = exact_tree(repo, baseline["baseline"], baseline["tree"])
    expected = {}
    for item in baseline["files"]:
        if item["path"] in expected:
            raise ValueError(f"duplicate inventory path: {item['path']}")
        expected[item["path"]] = (item["mode"], item["type"], item["blob"])
    if actual != expected:
        raise ValueError("inventory doesn't match every pinned tracked path and object")
    expected_methods = {(x["id"], x["path"]) for x in baseline["source_test_cases"]}
    if len({name for name, _ in expected_methods}) != len(baseline["source_test_cases"]):
        raise ValueError("duplicate baseline source-test identifier")
    pattern = re.compile(
        r"(?m)^\s*@Test(?:\([^)]*\))?\s*(?:public\s+)?fun\s+(\x60[^\x60]+\x60|[A-Za-z_][\w]*)\s*\("
    )
    actual_methods = set()
    for path in actual:
        if not (path.startswith("app/src/test/java/") and path.endswith(".kt")):
            continue
        source = git(repo, "show", f"{baseline['baseline']}:{path}").decode()
        actual_methods.update(
            (f"{Path(path).stem}.{name.strip(chr(96))}", path) for name in pattern.findall(source)
        )
    if actual_methods != expected_methods:
        raise ValueError("annotated Kotlin source test inventory is incomplete or contains unknown cases")
    actual_refs = {p for p in actual if p.startswith("docs/screenshots/") and p.endswith(".png")}
    if set(baseline["image_references"]) != actual_refs:
        raise ValueError("source screenshot reference inventory differs from the pinned tree")
    return actual


def template(baseline, features):
    return {
        "baseline": baseline["baseline"],
        "candidate": {"commit": None, "tree": None, "package": None, "min_android_api": None},
        "files": {x["path"]: {"disposition": "pending", "paths": []} for x in baseline["files"]},
        "source_test_cases": {x["id"]: [] for x in baseline["source_test_cases"]},
        "features": {x["id"]: [] for x in features},
    }


def require_keys(actual, expected, what, issues):
    actual, expected = set(actual), set(expected)
    for key in sorted(expected - actual):
        issues.append(f"{what}: no mapping for {key}")
    for key in sorted(actual - expected):
        issues.append(f"{what}: unknown entry {key}")


def validate_path(path, paths):
    if not isinstance(path, str):
        return False
    parts = PurePosixPath(path).parts
    return (
        bool(parts) and parts[0] == "rust-app" and ".." not in parts
        and path in paths and paths[path][0] in {"100644", "100755"}
    )


def receipt_index(paths, candidate, issues):
    results, seen = {}, set()
    for path in paths:
        data = json_file(path)
        for field in ("commit", "tree", "package"):
            if data[field] != candidate[field]:
                issues.append(f"{path.name}: receipt {field} differs from candidate")
                break
        else:
            scope = data["scope"]
            if scope not in SCOPES:
                issues.append(f"{path.name}: unknown evidence scope")
                continue
            if not data.get("reviewer") or not data.get("run"):
                issues.append(f"{path.name}: missing provenance (reviewer/run)")
                continue
            counts = [data.get(x) for x in ("passed", "failed", "skipped")]
            passed, failed, skipped = counts
            if any(type(x) is not int or x < 0 for x in counts) or passed == 0 or failed or skipped:
                issues.append(f"{path.name}: requires positive passes and zero failed/skipped")
                continue
            checks = data["check_ids"]
            if (
                not isinstance(checks, list) or not checks
                or any(not isinstance(x, str) or not x.strip() for x in checks)
                or len(set(checks)) != len(checks) or passed < len(checks)
            ):
                issues.append(f"{path.name}: invalid or duplicate concrete check IDs")
                continue
            artifact = data["artifact"]
            leaf = Path(artifact["name"])
            if leaf.name != str(leaf) or not re.fullmatch(r"[A-Za-z0-9][A-Za-z0-9._-]*", leaf.name):
                issues.append(f"{path.name}: evidence must be a relative sibling file")
                continue
            evidence = path.parent / leaf
            if not evidence.is_file() or evidence.is_symlink() or not evidence.stat().st_size:
                issues.append(f"{path.name}: missing nonempty evidence digest target")
                continue
            with evidence.open("rb") as stream:
                actual_digest = hashlib.file_digest(stream, "sha256").hexdigest()
            if artifact["sha256"] != actual_digest:
                issues.append(f"{path.name}: evidence file digest mismatch")
                continue
            for check in checks:
                key = scope + ":" + check
                if key in seen:
                    issues.append(f"{path.name}: duplicate evidence check {key}")
                seen.add(key)
                results[key] = scope
    return results


def audit(repo, baseline, features, mapping, receipts, requested_scopes):
    issues = []
    if mapping["baseline"] != PIN or baseline["baseline"] != PIN:
        raise ValueError("mapping must target the exact bd6bf45 acceptance pin")
    require_keys(mapping, template(baseline, features), "mapping", issues)
    candidate = mapping["candidate"]
    paths = exact_tree(repo, candidate["commit"], candidate["tree"])
    if git(repo, "rev-parse", "HEAD").decode().strip() != candidate["commit"]:
        issues.append("repository HEAD is not the evidence candidate")
    if git(repo, "status", "--porcelain=v1", "--untracked-files=all"):
        issues.append("repository is not clean; candidate evidence cannot bind to HEAD")
    if (
        not isinstance(candidate["package"], str)
        or not re.fullmatch(r"[a-z][a-z0-9_]*(?:\.[a-z][a-z0-9_]*){2,}", candidate["package"])
        or candidate["package"] == PKG
    ):
        issues.append("prototype must have an independent valid Android application ID")
    if type(candidate["min_android_api"]) is not int or candidate["min_android_api"] != 29:
        issues.append("prototype must preserve baseline Android 10 / API 29 minimum")
    feat_index = {x["id"]: x for x in features}
    available = receipt_index(receipts, candidate, issues)
    expected_files = {x["path"]: x for x in baseline["files"]}
    require_keys(mapping["files"], expected_files, "file inventory", issues)
    for path, item in mapping["files"].items():
        if path not in expected_files:
            continue
        role = expected_files[path]["role"]
        disposition, refs = item["disposition"], item["paths"]
        if disposition == "pending":
            issues.append(f"file inventory: {path} pending")
        elif disposition == "reference_only":
            if role in RUNTIME or refs:
                issues.append(f"file inventory: {path} cannot be reference-only or point at implementation")
        elif disposition not in {"implemented", "replaced"} or not refs or not all(validate_path(ref, paths) for ref in refs):
            issues.append(f"file inventory: {path} has no existing tracked Rust implementation/equivalent")
    methods = {x["id"] for x in baseline["source_test_cases"]}
    require_keys(mapping["source_test_cases"], methods, "source tests", issues)
    for method, refs in mapping["source_test_cases"].items():
        if not refs or any(ref not in available for ref in refs):
            issues.append(f"source tests: {method} lacks a concrete passing equivalent")
    require_keys(mapping["features"], feat_index, "behavior", issues)
    open_features = 0
    for id_, refs in mapping["features"].items():
        if id_ not in feat_index:
            continue
        scopes = {available[ref] for ref in refs if ref in available}
        expected = set(feat_index[id_]["required_scopes"]) & requested_scopes
        missing = expected - scopes
        if missing:
            open_features += 1
            issues.append(f"behavior: {id_} missing {', '.join(sorted(missing))}")
        for ref in refs:
            if ref not in available:
                issues.append(f"behavior: {id_} has unverified evidence {ref}")
    return {
        "status": "incomplete" if issues else "traceability-complete",
        "baseline": PIN,
        "scopes": sorted(requested_scopes),
        "candidate_commit": candidate["commit"],
        "open_feature_rows": open_features,
        "issue_count": len(issues),
        "issues": issues,
        "release_authorized": False,
        "note": "Structural check only; independent evidence review required. Not a release, 1,000-round or real-device claim.",
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("command", choices=("verify-baseline", "template", "audit"))
    parser.add_argument("--repo", default=".")
    parser.add_argument("--mapping", type=Path)
    parser.add_argument("--receipt", action="append", type=Path, default=[])
    parser.add_argument("--scope", action="append", choices=sorted(SCOPES), default=[])
    ns = parser.parse_args()
    baseline = json_file(QA / "baseline.json")
    features = json_file(QA / "features.json")
    if baseline["baseline"] != PIN:
        raise ValueError("original acceptance pin must not change")
    if len(features) != 32 or len({x["id"] for x in features}) != 32:
        raise ValueError("expected exactly 32 distinct pinned feature rows")
    baseline_paths = {x["path"] for x in baseline["files"]}
    for row in features:
        if (set(row) != {"id", "baseline_refs", "required_scopes", "acceptance"}
                or not row["baseline_refs"] or not set(row["baseline_refs"]) <= baseline_paths
                or not row["required_scopes"] or not set(row["required_scopes"]) <= SCOPES
                or not row["acceptance"]):
            raise ValueError(f"invalid or unpinned feature row: {row['id']}")
    if ns.command == "template":
        print(json.dumps(template(baseline, features), indent=2))
        return 0
    verify_inventory(ns.repo, baseline)
    if ns.command == "verify-baseline":
        print(json.dumps({
            "baseline": PIN, "tree": baseline["tree"], "tracked": len(baseline["files"]),
            "source_methods": len(baseline["source_test_cases"]),
            "references": len(baseline["image_references"]),
            "pinned_rows": len(features),
        }))
        return 0
    if not ns.mapping:
        parser.error("audit needs --mapping")
    result = audit(ns.repo, baseline, features, json_file(ns.mapping), ns.receipt, set(ns.scope or SCOPES))
    print(json.dumps(result, indent=2))
    return 1 if result["issue_count"] else 0


if __name__ == "__main__":
    try:
        sys.exit(main())
    except (KeyError, ValueError, TypeError, AttributeError, OSError, subprocess.CalledProcessError) as error:
        print(f"Parity check refused incomplete or invalid evidence: {error}", file=sys.stderr)
        sys.exit(2)
