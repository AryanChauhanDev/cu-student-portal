#!/usr/bin/env python3
"""Check the pinned CU release inputs from a clean clone; no runtime claims."""
import argparse
from collections import Counter
import hashlib
from html.parser import HTMLParser
import json
from pathlib import Path
import re
import subprocess
import sys
import xml.etree.ElementTree as ET

# A verification command must not dirty the checkout it is checking.
sys.dont_write_bytecode = True

from parity import PIN, git, git_tree, json_file, verify_inventory

REFERENCE_RELEASE_SOURCE = "0da40c19c8aa24eaaabbb090311a7577eab24198"
# Includes the reviewed offline-session Marks assertions; no fixture exemption.
RELEASE_INPUT_SHA256 = "d74ea0abb10379682899f7a9e07e7e2b972d4b03411b7fd255fb879cb473b3e6"
# Root README is the sole approved legacy-documentation refresh; exact blob pinned.
PROJECT_README_BLOB = "acadcc4b4bef4df7ab8cb25fc2ae4970e6a7d9f3"
SELF_FILES = frozenset({
    "rust-app/qa/release_source_parity.py",
    "rust-app/qa/test_release_source_parity.py",
    "rust-app/qa/verify_final_code_parity.py",
    "rust-app/qa/verify_independent_inventory.py",
})
A = "rust-app/android/"
PACKAGE = "com/aryan/custudentportal/rustpreview/"
J = A + "src/main/java/" + PACKAGE
JT = A + "src/test/java/" + PACKAGE
SIM = A + "qa/robolectric/src/" + PACKAGE
PAGES = A + "academic_pages.rs"
RENDER = A + "render.rs"
Q = "rust-app/qa/"
S = "rust-app/src/"
T = "rust-app/tests/"
ST = "rust-app/crates/cu-store/tests/cuims_authority.rs"
ANDROID = "{http://schemas.android.com/apk/res/android}"

# The bd6 row IDs remain immutable. A bounded difference keeps the reviewed
# CUIMS feature while withdrawing a legacy/manual subflow. Neither it nor a
# named source anchor is a passing Android, live-session, or release receipt.
DELIBERATE_DIFFERENCES = {
    "optional_saved_password": "The app neither captures nor replays CUIMS credentials.",
    "backup_roundtrip": "Private encrypted export remains; restore/import into the academic workspace is retired.",
}
BOUNDED_DIFFERENCES = {
    "current_page_review": "Official preview/confirm remains; local text or clipboard import is retired.",
    "profile_home": "Confirmed profile only; manual profile fields and selected local portraits are retired.",
    "attendance_subjects": "Reviewed counts and subject data only; academic edits and attendance notes are retired.",
    "forecast": "Verified-count prediction remains; public calculator/what-if and manual forecast input are retired.",
    "timetable": "Reviewed timetable remains; local class add/edit/delete is retired.",
    "marks": "Reviewed marks and radar remain; manually entered marks are not exposed.",
    "results": "Reviewed results remain; manually entered grades or GPA are not exposed.",
    "module_messages": "Reviewed Messages remain; local academic CRUD is retired.",
    "module_date_sheet": "Reviewed Date Sheet remains; local academic CRUD is retired.",
    "module_leaves": "Reviewed Leaves remain; local academic CRUD is retired.",
    "module_notices": "Reviewed Notices remain; local academic CRUD is retired.",
    "module_fees": "Reviewed Fees remain; local academic CRUD is retired.",
    "module_hostel_mess": "Reviewed Hostel & Mess remains; local academic CRUD is retired.",
    "module_id_card": "Confirmed personal-reference fields and initials only; local photo selection is retired.",
    "offline_storage": "Protected cached CUIMS reads remain; mixed/manual legacy records are excluded.",
    "schema_and_migration": "Legacy files remain intact without promoting cached or labelled legacy rows to CUIMS authority.",
}
DEVICE_EVIDENCE_ONLY = frozenset((
    "backup_and_account_lifecycle_live", "app_identity_and_install", "visual_fixture_set",
))
REVIEWED_SECTIONS = (T+"section_confirmation.rs", "all_twelve_are_explicitly_confirmed_and_reopened")
MANUAL_DENIED = (
    T+"manual_editor_workbench.rs",
    "all_manual_academic_creation_and_existing_edit_routes_are_closed_without_writes",
)
PASTE_DENIED = (JT+"OriginPolicyTest.java", "no clipboard route, including the former exact URL")
EXPORT_ONLY = (A+"qa/PrivateDocumentGuardTest.java", "Export-only picker guard: retired import/photo denied")
OFFICIAL_READS = (ST, "every_reviewed_section_reopens_with_missing_and_reported_zero_distinct")
READ_ONLY_MODULES = (Q+"browser_cuims_only_private.py", "No entries in the saved CUIMS observation.")
ANCHORS = {
    "start_login": [
        (RENDER, "login_has_only_the_official_students_action_and_no_credential_fields"),
        (JT+"OriginPolicyTest.java", "one initial login origin"),
        (SIM+"ActivityLifecycleTest.java", "privateStartupWaitsReadsRegistryAndNeverShowsSavedRowsBeforeUnlock"),
    ],
    "optional_saved_password": [
        (J+"MainActivity.java", "setAcceptThirdPartyCookies(view, false)"),
        (Q+"browser_cuims_attendance.py", "password_page"),
        (RENDER, "login_has_only_the_official_students_action_and_no_credential_fields"),
    ],
    "official_origin": [(J+"OriginPolicy.java", "https://students.cuchd.in/"), (J+"MainActivity.java", "MIXED_CONTENT_NEVER_ALLOW"), (J+"MainActivity.java", "handler.cancel();")],
    "session_resume": [(J+"NativePinPrompt.java", "static PortalAccess portalAccess"), (J+"MainActivity.java", "nativeRequestPortalUnlock")],
    "student_account_binding": [
        (T+"section_confirmation.rs", "no_binding_or_record_for_changed_evidence_expiry_cancel_or_account"),
        (ST, "renaming_a_legacy_file_or_copying_another_owner_cannot_create_authority"),
    ],
    "autosync_navigation": [(J+"OfficialSectionController.java", "didAutoRead"), (J+"OfficialSectionController.java", "didCommitGet")],
    "extract_academic": [
        (A+"src/main/assets/cuims_visible_section.js", "openAcademicNavigation"),
        REVIEWED_SECTIONS, OFFICIAL_READS,
    ],
    "sync_receipt": [
        (S+"receipt_text.rs", "pub fn confirmed_status"),
        (T+"offline_unlocked.rs", "copyable_status_has_no_account_identity_titles_or_grades_and_requires_owner_unlock"),
    ],
    "current_page_review": [
        (J+"OfficialSectionController.java", "didConfirm"), REVIEWED_SECTIONS, PASTE_DENIED,
        (S+"local_paste/tests.rs", "all_paste_deep_links_are_closed_including_exact_legacy_routes"),
    ],
    "profile_home": [
        (PAGES, "fn home("), (S+"account_view.rs", "cuims_profile"),
        (T+"manual_editor_workbench.rs", "profile_editor_accepts_only_display_booleans_and_preserves_old_fields"),
    ],
    "attendance_subjects": [(PAGES, "fn scoped_subject("), OFFICIAL_READS, MANUAL_DENIED],
    "forecast": [
        (PAGES, "fn forecast_subject("),
        (S+"academics.rs", "pub fn scheduled_classes"),
        (RENDER, "retired_and_unauthenticated_routes_fail_closed"),
        (SIM+"ForecastExitTest.java", "forgedManualRoutesCannotReplacePrivateWorkspaceOrOpenAnEditor"),
    ],
    "syllabus_course_plan": [(PAGES, "Course plan"), REVIEWED_SECTIONS],
    "timetable": [(J+"LocalCivilClock.java", "class LocalCivilClock"), (PAGES, "Up next"), MANUAL_DENIED],
    "marks": [(PAGES, "fn marks("), OFFICIAL_READS, MANUAL_DENIED],
    "results": [(PAGES, "fn results("), (S+"academics.rs", "pub fn weighted_grade"), OFFICIAL_READS, MANUAL_DENIED],
    "module_messages": [(PAGES, '("messages",'), (S+"sync.rs", "Self::Messages => Section::Messages"), OFFICIAL_READS, MANUAL_DENIED, READ_ONLY_MODULES],
    "module_date_sheet": [(PAGES, "Module::DateSheet"), (S+"civil_day.rs", "pub fn countdown"), OFFICIAL_READS, MANUAL_DENIED, READ_ONLY_MODULES],
    "module_leaves": [(PAGES, '("leaves",'), (S+"sync.rs", "Self::Leaves => Section::Leaves"), OFFICIAL_READS, MANUAL_DENIED, READ_ONLY_MODULES],
    "module_notices": [(PAGES, '("notices",'), (S+"sync.rs", "Self::Notices => Section::Notices"), OFFICIAL_READS, MANUAL_DENIED, READ_ONLY_MODULES],
    "module_fees": [(PAGES, "Module::Fees"), (PAGES, "fn money("), OFFICIAL_READS, MANUAL_DENIED, READ_ONLY_MODULES],
    "module_hostel_mess": [(PAGES, '("hostel",'), (S+"sync.rs", "Self::HostelMess => Section::HostelMess"), OFFICIAL_READS, MANUAL_DENIED, READ_ONLY_MODULES],
    "module_id_card": [(PAGES, "local_photo_is_ignored_and_uid_requires_explicit_reveal"), EXPORT_ONLY],
    "settings_navigation": [
        (J+"PrimaryTabs.java", "class PrimaryTabs"),
        (J+"MainActivity.java", "HapticFeedbackConstants"),
        (SIM+"SyncActionLinksTest.java", "protectedSettingsAndSyncOfferOfficialEntryAndRedactedCopyButNotPaste"),
    ],
    "offline_storage": [
        (S+"offline_session.rs", "open_cuims_read_only"),
        (T+"offline_unlocked.rs", "disk_rows_only_after_one_use_unlock_and_only_for_current_view"),
        (ST, "legacy_files_and_labels_never_become_authenticated_observations"),
    ],
    "schema_and_migration": [
        ("rust-app/crates/cu-store/src/lib.rs", 'include_str!("../schema/room_v2.sql")'),
        (ST, "renaming_a_legacy_file_or_copying_another_owner_cannot_create_authority"),
    ],
    "backup_roundtrip": [
        EXPORT_ONLY,
        (J+"PrivateDocumentController.java", "Encrypted backup written and checked byte for byte."),
        (ST, "valid_manual_paste_and_labelled_backup_inputs_cannot_write_the_cuims_namespace"),
    ],
    "pin_biometric_lock": [(T+"app_pin_policy.rs", "biometric_alternative_is_explicit_and_current_pin_keeps_its_authority")],
    "wipe_and_screenshot_policy": [
        (J+"MainActivity.java", "FLAG_SECURE"),
        (SIM+"AcademicClearControllerTest.java", "showingReviewAndTappingAfterLeaseRevocationNeverWrites"),
        (J+"PreviewBrowserData.java", "deleteBrowsingData"),
    ],
    "backup_and_account_lifecycle_live": [(Q+"ANDROID_DEVICE_ACCEPTANCE.md", "CUIMS")],
    "app_identity_and_install": [(A+"src/main/AndroidManifest.xml", 'android:minSdkVersion="29"')],
    "visual_fixture_set": [("rust-app/docs/BD6_SCREEN_AUDIT.md", "Android")],
}

PUBLIC_LINKS = {
    "startup": [],
    "returning": ["/offline/unlock"],
    "startup-unavailable": ["/screen/retry-startup"],
    "login": ["/portal/students"],
    "portal-blocked": ["/screen/login"],
    "portal-unavailable": ["/screen/login"],
}


def verify_public_entry_source(source):
    """Check trusted static Rust entry fragments; browser/Android tests stay separate."""
    producer = source.split("#[cfg(test)]", 1)[0]
    match = producer.partition("let (heading, body) = match route {")[2]
    match = match.partition("_ => academic_pages::content")[0]
    arms = re.findall(
        r'(?ms)^ *"([a-z-]+)"\s*=>\s*\(\s*"[^"\n]+",\s*r#"(.*?)"#\s*\.into\(\),\s*\),',
        match,
    )
    class EntryFragment(HTMLParser):
        def __init__(self):
            super().__init__()
            self.links = []
            self.disallowed = False

        def handle_starttag(self, tag, attrs):
            self.disallowed |= tag in {"form", "input", "textarea", "select", "button", "iframe", "script", "meta", "object", "embed"}
            for key, value in attrs:
                self.disallowed |= key.startswith("on")
                if key == "href":
                    self.disallowed |= tag != "a"
                    self.links.append(value)

    actual = {}
    disallowed = False
    for route, markup in arms:
        fragment = EntryFragment()
        fragment.feed(markup)
        fragment.close()
        actual[route] = fragment.links
        disallowed |= fragment.disallowed
    if (len(arms) != len(PUBLIC_LINKS) or actual != PUBLIC_LINKS or disallowed
            or "script-src 'none'; form-action 'none'" not in producer):
        raise ValueError("CUIMS-only public entry policy differs")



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
    groups = (set(DELIBERATE_DIFFERENCES), set(BOUNDED_DIFFERENCES), set(DEVICE_EVIDENCE_ONLY))
    exceptions = set().union(*groups)
    if len(exceptions) != sum(map(len, groups)) or not exceptions.issubset(ids):
        raise ValueError("CUIMS-only disposition groups overlap or refer to unknown rows")
    public_source = git(repo, "show", f"{head}:{RENDER}").decode("utf-8")
    verify_public_entry_source(public_source)
    docs = {RENDER: public_source}
    for refs in ANCHORS.values():
        for path, needle in refs:
            if path not in candidate:
                raise ValueError(f"missing tracked anchor file: {path}")
            if path not in docs:
                docs[path] = git(repo, "show", f"{head}:{path}").decode("utf-8")
            if needle not in docs[path]:
                raise ValueError(f"missing exact source anchor: {path}::{needle}")
    manifest = ET.fromstring(docs[A+"src/main/AndroidManifest.xml"])
    if (manifest.get(ANDROID+"versionName") != "1.9.1-identity-preview" or manifest.get(ANDROID+"versionCode") != "14"):
        raise ValueError("Android preview version differs")
    if manifest.attrib.get("package") != "com.aryan.custudentportal.rustpreview":
        raise ValueError("legacy and preview package identity must be distinct")
    gradle_text = git(repo, "show", f"{head}:{A}webkit-preview/build.gradle").decode("utf-8")
    sdk_script = git(repo, "show", f"{head}:{A}build-preview.sh").decode("utf-8")
    packaged_id = "com.aryan.custudentportal.rustpreview.identityrepair"
    launcher = manifest.find("./application/activity")
    if (f"applicationId '{packaged_id}'" not in gradle_text
            or "--rename-manifest-package " + packaged_id not in sdk_script
            or "versionCode 14" not in gradle_text or "versionName '1.9.1-identity-preview'" not in gradle_text
            or launcher is None or launcher.get(ANDROID+"name") != "com.aryan.custudentportal.rustpreview.MainActivity"):
        raise ValueError("packaged co-install identity or version differs")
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
    dispositions = {
        row: (
            "deliberate_difference" if row in DELIBERATE_DIFFERENCES else
            "connected_with_bounded_difference" if row in BOUNDED_DIFFERENCES else
            "device_evidence_only" if row in DEVICE_EVIDENCE_ONLY else
            "implemented_connected"
        )
        for row in ids
    }
    return {
        "candidate": head, "tree": tree, "reference_release_source": REFERENCE_RELEASE_SOURCE, "baseline": PIN,
        "release_inputs_sha256": digest, "release_inputs_tracked": count, "legacy_unchanged_paths": len(legacy) - 1, "legacy_documentation_updated_paths": ["README.md"],
        "baseline_named_methods": len(baseline["source_test_cases"]), "visual_reference_count": len(baseline["image_references"]),
        "named_source_anchor_checks": sum(map(len, ANCHORS.values())),
        "obligations": len(ids), "source_dispositions": dict(Counter(dispositions.values())),
        "deliberate_product_differences": DELIBERATE_DIFFERENCES,
        "bounded_product_differences": BOUNDED_DIFFERENCES,
        "device_evidence_items": [row for row, state in dispositions.items() if state == "device_evidence_only"],
        "audits": ["immutable legacy tree", "pinned release inputs", "tracked per-row anchors",
                   "CUIMS-only public entry fragments", "Android min/package",
                   "app backup/transfer exclusions", "source WebView security controls"],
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
