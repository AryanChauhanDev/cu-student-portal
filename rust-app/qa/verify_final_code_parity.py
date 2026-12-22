#!/usr/bin/env python3
"""Audit pinned CU parity evidence anchors, not runtime acceptance.

Historical evidence dispositions are triage metadata. Some newer implementations
are complete at source level; this program does not turn assertions into passes.
"""
import argparse
from collections import Counter
import json
from pathlib import Path
import re
import subprocess
import sys

# A verification command must not dirty the checkout it is checking.
sys.dont_write_bytecode = True

import release_source_parity

QA = Path(__file__).resolve().parent
REPO = QA.parents[1]
BASE = "bd6bf45332a21a916d0a719953285b437ac0ba9e"
CANDIDATE = "0e35bf795e24416eb77d512dcafcce77ce43aada"
TREE = "b76ca7f6ea242f7db1faa1aa0503a23397de364b"
CENSUS = "FINAL-CODE-PARITY-0e35bf7.md"
ADAPTER = "rust-app/android/src/main/assets/cuims_visible_section.js"
TESTS = "rust-app/src/sync/tests.rs"
SECTIONS = "rust-app/tests/section_confirmation.rs"
JAVA = "rust-app/android/src/main/java/com/aryan/custudentportal/rustpreview/"


def jsonfile(name):
    return json.loads((QA / name).read_text(encoding="utf-8"))


# A point update requires an exact named anchor and its own scope. Remaining
# paths and methods retain their historical triage disposition, not a pass.
METHOD_UPDATES = {
    "LogicTest.parseMarks": ("assertion_present", TESTS, "parsed_marks_include_zero_and_distinct_exams_without_guessed_scores"),
    "PortalImportTest.marksColumns": ("assertion_present", TESTS, "parsed_marks_include_zero_and_distinct_exams_without_guessed_scores"),
    "PortalSyncTest.webViewEvaluationFailuresAreNotEmptyPages": ("assertion_present", TESTS, "transient_reads_are_bounded_and_not_mislabeled_as_missing"),
    "PortalSyncTest.expiredSessionStopsNavigation": ("assertion_present", TESTS, "session_expiry_discards_staged_rows_without_writes"),
    "RoomSyncTest.actualOfflineBrowserResponsesReachEveryStoredSection": ("synthetic_partial", SECTIONS, "all_twelve_are_explicitly_confirmed_and_reopened"),
    "RoomSyncTest.dashboardToStoredFieldsAndIndependentTimestamps": ("synthetic_partial", "rust-app/crates/cu-store/tests/services.rs", "explicit_profile_identity_and_fresh_field_receipts_are_independent_of_preferences"),
    "RoomSyncTest.logoutCannotReassignSavedRecordsToAnotherUid": ("assertion_present", "rust-app/qa/offline-session-jni/MainActivity.java", "cannot reuse unlocked handle with different account directory"),
    "SecurityTest.pinHashVerify": ("assertion_present", "rust-app/tests/app_pin_policy.rs", "stored_records_hold_distinct_salts_and_only_verifiers"),
    "SecurityTest.pinValidation": ("assertion_present", "rust-app/tests/app_pin_policy.rs", "invalid_setup_and_foreign_policy_fail_closed"),
    "SecurityTest.attemptPolicyWipeAtFive": ("deliberate_difference", "rust-app/tests/app_pin_policy.rs", "pin_lifecycle_restarts_and_reaches_non_destructive_lockout"),
    "SecurityTest.rootCheckListsPresent": ("assertion_present", JAVA+"AndroidDeviceAdmission.java", "com.topjohnwu.magisk"),
    "SyncParserTest.divGridExtractorJson": ("deliberate_difference", TESTS, "wrong_section_and_estimated_attendance_are_never_persisted"),
    "SyncParserTest.tableTimetableExtractorJson": ("assertion_present", TESTS, "bd6_frozen_weekday_rowspan_preserves_both_visible_periods"),
    "SyncParserTest.dateSheetRowsParseWithCountdownDate": ("assertion_present", TESTS, "date_sheet_keeps_explicit_room_seat_and_time_and_rejects_invalid_calendar_dates"),
    "SyncParserTest.garbageSubjectCleanupPredicate": ("deliberate_difference", TESTS, "typed_parser_refuses_wrong_page_ambiguous_header_and_unrecognized_nav"),
    "SyncRegressionTest.portableBackupRoundTrip": ("assertion_present", "rust-app/crates/cu-store/tests/services.rs", "encrypted_five_array_roundtrip_reopens_and_rejects_modified_data"),
}
PATH_UPDATES = {
    "app/src/main/java/com/aryan/custudentportal/domain/BackupEnvelope.kt": (
        "replacement_present","rust-app/crates/cu-store/src/backup.rs","Backup"),
    "app/src/main/java/com/aryan/custudentportal/domain/PortalMenu.kt": (
        "replacement_present",ADAPTER,"openAcademicNavigation"),
    "app/src/main/java/com/aryan/custudentportal/ui/SecurityUi.kt": (
        "scoped_replacement",JAVA+"NativePinPrompt.java","showUnlock"),
    "app/src/main/res/drawable/ic_launcher_background.xml": (
        "replacement_present","rust-app/android/src/main/res/drawable/ic_launcher_background.xml","vector"),
    "app/src/main/res/drawable/ic_launcher_foreground.xml": (
        "replacement_present","rust-app/android/src/main/res/drawable/ic_launcher_foreground.xml","vector"),
    "app/src/main/res/font/inter_regular.ttf": (
        "replacement_present","rust-app/android/render.rs","font-family:Inter"),
    "app/src/main/res/mipmap-anydpi-v26/ic_launcher.xml": (
        "replacement_present","rust-app/android/src/main/res/mipmap-anydpi-v26/ic_launcher.xml","adaptive-icon"),
    "app/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml": (
        "replacement_present","rust-app/android/src/main/res/mipmap-anydpi-v26/ic_launcher_round.xml","adaptive-icon"),
    "app/src/test/java/com/aryan/custudentportal/SecurityTest.kt": (
        "scoped_replacement","rust-app/tests/app_pin_policy.rs","invalid_setup_and_foreign_policy_fail_closed"),
}


def git(*args):
    return subprocess.check_output(["git", "-C", str(REPO), *args])


def unique_map(rows, key):
    out = {r[key]:r for r in rows}
    if len(out)!=len(rows):
        raise ValueError(f"duplicate {key}")
    return out


def counts(measured):
    return dict(sorted(Counter(v["triage"] for v in measured.values()).items()))


def audit():
    base, board, features = (jsonfile(x) for x in ("baseline.json","independent_parity_bd6.json","features.json"))
    if base["baseline"] != BASE or board["source_baseline"] != BASE:
        raise ValueError("baseline changed")
    if git("rev-parse", CANDIDATE+"^{tree}").decode().strip() != TREE:
        raise ValueError("candidate/tree mismatch")
    original = set(git("ls-tree","-r","--name-only",BASE).decode().splitlines())
    candidate = dict(line.split("\t",1)[::-1] for line in git("ls-tree","-r",CANDIDATE).decode().splitlines())
    basepaths=unique_map(base["files"],"path")
    basemethods=unique_map(base["source_test_cases"],"id")
    if len(original)!=80 or set(basepaths)!=original or len(basemethods)!=81:
        raise ValueError("expected all 80 source paths and 81 named methods")
    md=(QA/CENSUS).read_text()
    ordered = [x["id"] for x in features]
    rows = re.findall(r"^\| `([a-z_]+)` \| ([^|]+?) \|",md,re.M)
    if [k for k,_ in rows] != ordered or len(rows)!=32:
        raise ValueError("source assessment does not cover all 32 feature IDs")
    class_counts=Counter(s for _,s in rows)
    if class_counts!={"implemented":26,"partial":2,"evidence-only":3,"deliberate difference":1}:
        raise ValueError(f"unexpected code census: {class_counts}")

    cache={}
    def anchor(path, text):
        if path not in candidate:
            return False
        if not text:
            return True
        if path not in cache:
            cache[path]=git("show",f"{CANDIDATE}:{path}").decode(errors="replace")
        return text in cache[path]

    def assess(prior, known, expected):
        exact=unique_map(prior, "id")
        if set(exact)!=expected or not set(known).issubset(expected):
            raise ValueError("historical ledger incompleteness or stale update")
        mapping={}
        for name,past in exact.items():
            if name in known:
                status,path,needle=known[name]
                if not anchor(path,needle):
                    raise ValueError(f"new candidate anchor mismatch: {name}: {path}::{needle}")
                mapping[name]={"triage":status,"candidate_anchor":f"{path}::{needle}"}
                continue
            remaining = [f"{ref['candidate_path']}::{ref['anchor']}" for ref in past["evidence"]
                         if anchor(ref["candidate_path"],ref["anchor"])]
            state = ("historical_"+past["disposition"]) if remaining else "recheck_changed_anchor"
            mapping[name]={"triage":state,"candidate_anchors_surviving":remaining}
        return mapping

    paths=assess(board["paths"],PATH_UPDATES,original)
    methods=assess(board["method_equivalents"],METHOD_UPDATES,set(basemethods))
    return {"baseline":BASE,"candidate":CANDIDATE,"tree":TREE,"code_census":dict(class_counts),
            "tracked_paths":len(paths),"named_methods":len(methods),"path_triage":counts(paths),
            "method_triage":counts(methods),"paths":paths,"methods":methods,
            "physical_android_accepted":False,"live_cuims_accepted":False,"acceptance":False}


def main():
    cli=argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--full",action="store_true",help="print historical named paths and methods")
    cli.add_argument("--historical",action="store_true",help="inspect the archived unpublished comparison (object required)")
    args=cli.parse_args()
    if not args.historical:
        if args.full:
            cli.error("--full requires --historical; current source anchors are in release_source_parity.py")
        return release_source_parity.main([])
    r=audit()
    if not args.full:
        r={k:v for k,v in r.items() if k not in {"paths","methods"}}
    print(json.dumps(r,indent=2))


if __name__=="__main__":
    sys.exit(main())
