#!/usr/bin/env python3
"""Check the exact independent parity snapshot inventory, not feature acceptance."""
import argparse
from collections import Counter
import json
from pathlib import Path
import subprocess
import sys

# A verification command must not dirty the checkout it is checking.
sys.dont_write_bytecode = True

import release_source_parity

QA = Path(__file__).resolve().parent
REPO = QA.parents[1]
STATES = {"verified_offline", "partial", "absent", "requires_device",
          "intentional_difference", "reference_only"}

def document(name):
    return json.loads((QA / name).read_text(encoding="utf-8"))

def main():
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--historical",action="store_true",help="verify historical evidence anchors (object required)")
    args = cli.parse_args()
    if not args.historical:
        return current()
    return historical()

def current():
    base, spec = document("baseline.json"), document("features.json")
    board = document("independent_parity_bd6.json")
    if board["source_baseline"] != base["baseline"]:
        raise SystemExit("historical inventory baseline differs from the release reference")
    expected = {
        "features": [x["id"] for x in spec],
        "paths": [x["path"] for x in base["files"]],
        "method_equivalents": [x["id"] for x in base["source_test_cases"]],
    }
    for kind, ids in expected.items():
        if Counter(x["id"] for x in board[kind]) != Counter(ids):
            raise SystemExit(f"{kind}: expected each exact inventory ID once")
        for row in board[kind]:
            if row["disposition"] not in STATES or not row["assessment"] or not row["evidence"]:
                raise SystemExit(f"{row['id']}: incomplete historical disposition metadata")
    try:
        result = release_source_parity.audit(REPO)
    except (ValueError, KeyError, TypeError, OSError, subprocess.CalledProcessError) as error:
        raise SystemExit(f"Current independent source inventory refused input: {error}") from error
    result["historical_inventory_counts"] = {kind: len(ids) for kind, ids in expected.items()}
    result["historical_anchors_replayed"] = False
    print(json.dumps(result, indent=2))
    return 0

def historical():
    base, spec = document("baseline.json"), document("features.json")
    board = document("independent_parity_bd6.json")
    if board["source_baseline"] != base["baseline"]:
        raise SystemExit("source is not the requested exact baseline")
    git_check = subprocess.run(("git", "-C", str(REPO), "cat-file", "-e",
                                board["comparison_source"] + "^{commit}"), check=False)
    if git_check.returncode:
        raise SystemExit("missing exact comparison commit")
    expected = {
        "features": [x["id"] for x in spec],
        "paths": [x["path"] for x in base["files"]],
        "method_equivalents": [x["id"] for x in base["source_test_cases"]],
    }
    extra = set(board["additional_local_qa_tests"])
    missing = []
    summary = {}
    for kind, ids in expected.items():
        rows = board[kind]
        if Counter(x["id"] for x in rows) != Counter(ids):
            raise SystemExit(f"{kind}: expected each exact inventory ID once")
        summary[kind] = Counter()
        for row in rows:
            state, refs = row["disposition"], row["evidence"]
            if state not in STATES or not row["assessment"] or not refs:
                raise SystemExit(f"{row['id']}: missing or invalid disposition/evidence")
            summary[kind][state] += 1
            if kind == "features" and state in {"reference_only", "verified_offline"}:
                # A structured archive by itself cannot mark an end-to-end acceptance item.
                raise SystemExit(f"{row['id']}: named evidence does not fulfill device/business acceptance")
            for ref in refs:
                path, needle = ref["candidate_path"], ref["anchor"]
                parts = Path(path).parts
                if parts[0] != "rust-app" or ".." in parts:
                    raise SystemExit(f"{row['id']}: invalid evidence path")
                if path in extra:
                    payload = (REPO / path).read_text(encoding="utf-8") if (REPO / path).is_file() else None
                else:
                    pinned = subprocess.run(("git", "-C", str(REPO), "show", f"{board['comparison_source']}:{path}"),
                                            capture_output=True, text=True, check=False)
                    payload = pinned.stdout if not pinned.returncode else None
                if payload is None or (needle and needle not in payload):
                    missing.append((row["id"], path, needle))
    if missing:
        print(json.dumps({"invalid_evidence": missing}, indent=2), file=sys.stderr)
        return 1
    print(json.dumps({"source_baseline": base["baseline"], "comparison": board["comparison_source"],
                      "statically_mapped": summary, "complete": False,
                      "note": "Inventory and anchor validation only. Open dispositions are not passes."}, indent=2))
    return 0

if __name__ == "__main__":
    sys.exit(main())
