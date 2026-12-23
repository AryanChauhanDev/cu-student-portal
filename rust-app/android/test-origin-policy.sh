#!/usr/bin/env bash
set -euo pipefail
android="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
tmp="$(mktemp -d "${TMPDIR:-/tmp}/cu-origin-policy.XXXXXXXX")"
trap 'rm -rf -- "$tmp"' EXIT
pkg=com/aryan/custudentportal/rustpreview
if [[ -n "${ECJ_JAR:-}" ]]; then compiler=(java -jar "$ECJ_JAR"); else compiler=(javac); fi
"${compiler[@]}" -encoding UTF-8 -d "$tmp" \
  "$android/src/main/java/$pkg/OriginPolicy.java" \
  "$android/src/main/java/$pkg/ProfileIdentityWait.java" \
  "$android/src/test/java/$pkg/ProfileIdentityWaitTest.java" \
  "$android/src/main/java/$pkg/EditorRoutes.java" \
  "$android/src/main/java/$pkg/PasteRoutes.java" \
  "$android/src/main/java/$pkg/AttendanceReviewGate.java" \
  "$android/src/test/java/$pkg/OriginPolicyTest.java" \
  "$android/src/test/java/$pkg/AttendanceReviewGateTest.java" \
  "$android/src/main/java/$pkg/DeviceAdmission.java" \
  "$android/src/test/java/$pkg/DeviceAdmissionTest.java" \
  "$android/src/main/java/$pkg/OfflineUnlockGate.java" \
  "$android/src/test/java/$pkg/OfflineUnlockGateTest.java" \
  "$android/src/main/java/$pkg/OfficialSectionController.java" \
  "$android/src/test/java/$pkg/OfficialSectionControllerTest.java" \
  "$android/src/main/java/$pkg/LocalCivilClock.java" \
  "$android/src/test/java/$pkg/LocalCivilClockTest.java" \
  "$android/src/main/java/$pkg/PortalPaneLease.java" \
  "$android/src/test/java/$pkg/PortalPaneLeaseTest.java" \
  "$android/src/main/java/$pkg/PrimaryTabs.java" \
  "$android/src/test/java/$pkg/PrimaryTabsTest.java" \
  "$android/src/main/java/$pkg/AndroidRequestCodes.java" \
  "$android/src/main/java/$pkg/PrivateDocumentGuard.java" \
  "$android/qa/PrivateDocumentGuardTest.java" \
  "$android/src/main/java/$pkg/UiFeedbackPolicy.java" \
  "$android/src/test/java/$pkg/UiFeedbackPolicyTest.java"
java -cp "$tmp" com.aryan.custudentportal.rustpreview.OriginPolicyTest
java -cp "$tmp" com.aryan.custudentportal.rustpreview.AttendanceReviewGateTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.DeviceAdmissionTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.OfflineUnlockGateTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.OfficialSectionControllerTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.LocalCivilClockTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.PortalPaneLeaseTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.PrimaryTabsTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.PrivateDocumentGuardTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.UiFeedbackPolicyTest

java -cp "$tmp" com.aryan.custudentportal.rustpreview.ProfileIdentityWaitTest
