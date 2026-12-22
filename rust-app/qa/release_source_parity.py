#!/usr/bin/env python3
"""Check the pinned CU release inputs from a clean clone; no runtime claims."""
import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys
import xml.etree.ElementTree as ET

# A verification command must not dirty the checkout it is checking.
sys.dont_write_bytecode = True

from parity import PIN, git, git_tree, json_file, verify_inventory

REFERENCE_RELEASE_SOURCE = "0da40c19c8aa24eaaabbb090311a7577eab24198"
# Includes the reviewed offline-session Marks assertions; no fixture exemption.
RELEASE_INPUT_SHA256 = "5492246b313d49f8086efc0ea831f5e150ac127af2279b7d77eb82b625b5f246"
# Root README is the sole approved legacy-documentation refresh; exact blob pinned.
PROJECT_README_BLOB = "a54084bbe37e7c3628d33ac23e35f2303e26c68c"
SELF_FILES = frozenset({
    "rust-app/qa/release_source_parity.py",
    "rust-app/qa/test_release_source_parity.py",
    "rust-app/qa/verify_final_code_parity.py",
    "rust-app/qa/verify_independent_inventory.py",
})
A = "rust-app/android/"
J = A + "src/main/java/com/aryan/custudentportal/rustpreview/"
PAGES = A + "academic_pages.rs"
S = "rust-app/src/"
T = "rust-app/tests/"
ANDROID = "{http://schemas.android.com/apk/res/android}"
# Named source evidence. It is not a receipt for an Android or CUIMS run.
# Four non-implemented dispositions are bounded product decisions/evidence.
EXCEPTIONS = {
    "optional_saved_password": "deliberate_difference",
    "backup_and_account_lifecycle_live": "device_evidence_only",
    "app_identity_and_install": "device_evidence_only",
    "visual_fixture_set": "device_evidence_only",
}
ANCHORS = {
    "start_login": [(J+"MainActivity.java","nativeNewOfflineSession")],
    "optional_saved_password": [(J+"MainActivity.java","setAcceptThirdPartyCookies(view, false)")],
    "official_origin": [(J+"OriginPolicy.java","https://students.cuchd.in/"), (J+"MainActivity.java","MIXED_CONTENT_NEVER_ALLOW"),(J+"MainActivity.java","handler.cancel();")],
    "session_resume": [(J+"NativePinPrompt.java","static PortalAccess portalAccess"),(J+"MainActivity.java","nativeRequestPortalUnlock")],
    "student_account_binding": [(T+"section_confirmation.rs","no_binding_or_record_for_changed_evidence_expiry_cancel_or_account")],
    "autosync_navigation": [(J+"OfficialSectionController.java","didAutoRead"),(J+"OfficialSectionController.java","didCommitGet")],
    "extract_academic": [(A+"src/main/assets/cuims_visible_section.js","openAcademicNavigation"),(T+"section_confirmation.rs","all_twelve_are_explicitly_confirmed_and_reopened")],
    "sync_receipt": [(S+"receipt_text.rs","pub fn confirmed_status"),(T+"offline_unlocked.rs","copyable_status_has_no_account_identity_titles_or_grades_and_requires_owner_unlock")],
    "current_page_review": [(J+"OfficialSectionController.java","didConfirm"),(J+"PasteController.java","class PasteController")],
    "profile_home": [(PAGES,"fn home(")],
    "attendance_subjects": [(S+"note_editor.rs","fn "),(T+"visible_to_sqlite.rs","actual_commit_reopen_forecast_and_wrong_account_boundary")],
    "forecast": [(PAGES,"fn forecast_subject("),(S+"academics.rs","pub fn scheduled_classes")],
    "syllabus_course_plan": [(PAGES,"Course plan")],
    "timetable": [(J+"LocalCivilClock.java","class LocalCivilClock"),(PAGES,"Up next")],
    "marks": [(PAGES,"fn marks("),(PAGES,"radar")],
    "results": [(PAGES,"fn results("),(S+"academics.rs","pub fn weighted_grade")],
    "module_messages": [(PAGES,'("messages",'),(S+"sync.rs","Self::Messages => Section::Messages")],
    "module_date_sheet": [(PAGES,"Module::DateSheet"),(S+"civil_day.rs","pub fn countdown")],
    "module_leaves": [(PAGES,'("leaves",'),(S+"sync.rs","Self::Leaves => Section::Leaves")],
    "module_notices": [(PAGES,'("notices",'),(S+"sync.rs","Self::Notices => Section::Notices")],
    "module_fees": [(PAGES,"Module::Fees"),(PAGES,"fn money(")],
    "module_hostel_mess": [(PAGES,'("hostel",'),(S+"sync.rs","Self::HostelMess => Section::HostelMess")],
    "module_id_card": [(PAGES,"id_photo_renders_decoded_pixels_only_uid_only_on_explicit_reveal")],
    "settings_navigation": [(J+"PrimaryTabs.java","class PrimaryTabs"),(J+"MainActivity.java","HapticFeedbackConstants")],
    "offline_storage": [(T+"offline_unlocked.rs","disk_rows_only_after_one_use_unlock_and_only_for_current_view")],
    "schema_and_migration": [("rust-app/crates/cu-store/src/lib.rs",'include_str!("../schema/room_v2.sql")')],
    "backup_roundtrip": [("rust-app/crates/cu-store/tests/services.rs","encrypted_five_array_roundtrip_reopens_and_rejects_modified_data"),(J+"PrivateDocumentGuard.java","class PrivateDocumentGuard")],
    "pin_biometric_lock": [(T+"app_pin_policy.rs","biometric_alternative_is_explicit_and_current_pin_keeps_its_authority")],
    "wipe_and_screenshot_policy": [(J+"MainActivity.java","FLAG_SECURE"),(J+"AcademicClearController.java","class AcademicClearController"),(J+"PreviewBrowserData.java","deleteBrowsingData")],
    "backup_and_account_lifecycle_live": [("rust-app/qa/ANDROID_DEVICE_ACCEPTANCE.md","CUIMS")],
    "app_identity_and_install": [(A+"src/main/AndroidManifest.xml",'android:minSdkVersion="29"')],
    "visual_fixture_set": [("rust-app/docs/BD6_SCREEN_AUDIT.md","Android")],
}


def inputs_sha256(candidate):
    sha = hashlib.sha256()
    count = 0
    for name, (mode, kind, blob) in sorted(candidate.items()):
        if not name.startswith("rust-app/") or name in SELF_FILES:
            continue
        # Narrative QA/architecture notes are not APK/build/test inputs. Legacy
        # docs are separately covered by the byte-and-mode baseline check.
        if name.endswith(".md") and (name.startswith(("rust-app/qa/", "rust-app/docs/"))):
            continue
        if kind != "blob" or mode not in {"100644", "100755"}:
            raise ValueError(f"unexpected tracked special rewrite input: {name}")
        sha.update(f"{mode} {kind} {blob}\t{name}\0".encode("utf-8"))
        count += 1
    if not count:
        raise ValueError("candidate contains no rewrite inputs")
    return sha.hexdigest(), count


def audit(repo):
    if git(repo, "status", "--porcelain=v1", "--untracked-files=all"):
        raise ValueError("expected a clean checkout; no passing source receipt")
    head = git(repo, "rev-parse", "HEAD").decode().strip()
    tree = git(repo, "rev-parse", "HEAD^{tree}").decode().strip()
    baseline = json_file(repo / "rust-app/qa/baseline.json")
    features = json_file(repo / "rust-app/qa/features.json")
    if baseline["baseline"] != PIN:
        raise ValueError("only bd6bf45 is the accepted baseline")
    legacy = verify_inventory(repo, baseline)
    candidate = git_tree(repo, head)
    expected_legacy = dict(legacy)
    expected_legacy["README.md"] = ("100644", "blob", PROJECT_README_BLOB)
    if {p: data for p, data in candidate.items() if not p.startswith("rust-app/")} != expected_legacy:
        raise ValueError("legacy source paths, bytes, or modes differ")
    git(repo, "merge-base", "--is-ancestor", PIN, head)
    digest, count = inputs_sha256(candidate)
    if digest != RELEASE_INPUT_SHA256:
        raise ValueError(f"release input inventory mismatch: {digest}")
    ids = [row["id"] for row in features]
    if len(ids) != 32 or len(set(ids)) != 32 or set(ids) != set(ANCHORS):
        raise ValueError("release sources must cover exactly all 32 pinned row IDs")
    docs = {}
    for refs in ANCHORS.values():
        for path, needle in refs:
            if path not in candidate:
                raise ValueError(f"missing tracked anchor file: {path}")
            if path not in docs:
                docs[path] = git(repo, "show", f"{head}:{path}").decode("utf-8")
            if needle not in docs[path]:
                raise ValueError(f"missing exact source anchor: {path}::{needle}")
    manifest = ET.fromstring(docs[A+"src/main/AndroidManifest.xml"])
    if (manifest.get(ANDROID+"versionName") != "1.8-cuims-only-preview" or manifest.get(ANDROID+"versionCode") != "11"):
        raise ValueError("Android preview version differs")
    if manifest.attrib.get("package") != "com.aryan.custudentportal.rustpreview":
        raise ValueError("legacy and preview package identity must be distinct")
    sdk = manifest.find("uses-sdk")
    app = manifest.find("application")
    if (sdk is None or sdk.get(ANDROID+"minSdkVersion") != "29" or app is None
            or app.get(ANDROID+"allowBackup") != "false"
            or app.get(ANDROID+"fullBackupContent") != "false"
            or app.get(ANDROID+"usesCleartextTraffic") != "false"
            or app.get(ANDROID+"dataExtractionRules") != "@xml/data_extraction_rules"):
        raise ValueError("manifest privacy/install control differs")
    expected_domains = {"root","file","database","sharedpref","external","device_root",
                        "device_file","device_database","device_sharedpref"}
    rules = ET.fromstring(git(repo, "show", f"{head}:{A}src/main/res/xml/data_extraction_rules.xml"))
    for scope in ("cloud-backup", "device-transfer"):
        if {x.get("domain") for x in rules.findall(f"{scope}/exclude") if x.get("path") == "."} != expected_domains:
            raise ValueError(f"backup exclusion domains differ: {scope}")
    host = docs[J+"MainActivity.java"]
    if any(unsafe in host for unsafe in ("addJavascriptInterface", ".proceed()","setAcceptThirdPartyCookies(view, true)")):
        raise ValueError("unexpected Java bridge or TLS/cookie policy")
    dispositions = {row: EXCEPTIONS.get(row, "implemented_connected") for row in ids}
    return {
        "candidate": head, "tree": tree, "reference_release_source": REFERENCE_RELEASE_SOURCE, "baseline": PIN,
        "release_inputs_sha256": digest, "release_inputs_tracked": count, "legacy_unchanged_paths": len(legacy) - 1, "legacy_documentation_updated_paths": ["README.md"],
        "baseline_named_methods": len(baseline["source_test_cases"]), "visual_reference_count": len(baseline["image_references"]),
        "named_source_anchor_checks": sum(map(len, ANCHORS.values())),
        "obligations": len(ids), "source_dispositions": dict(Counter(dispositions.values())),
        "device_evidence_items": [row for row, state in dispositions.items() if state == "device_evidence_only"],
        "audits": ["immutable legacy tree", "pinned release inputs", "tracked per-row anchors",
                   "Android min/package", "app backup/transfer exclusions", "source WebView security controls"],
        "physical_android_accepted": False, "live_cuims_accepted": False, "acceptance": False,
        "note": "Static source evidence only. Connected code is not a runtime, phone, or release pass.",
    }


def main(argv=None):
    cli = argparse.ArgumentParser(description=__doc__)
    cli.add_argument("--repo", type=Path, default=Path(__file__).resolve().parents[2])
    args = cli.parse_args(argv)
    try:
        print(json.dumps(audit(args.repo.resolve()), indent=2))
    except (ValueError, KeyError, TypeError, OSError, ET.ParseError, subprocess.CalledProcessError) as error:
        print(f"Release source parity refused input: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
