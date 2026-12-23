#!/usr/bin/env bash
# Offline-by-default Android lifecycle QA: host Rust JNI + simulated API 34 only.
set -euo pipefail
app="$(cd "$(dirname "$0")/../../.." && pwd)"
: "${CU_ANDROID_GRADLE:=gradle}"
: "${ANDROID_HOME:=${ANDROID_SDK_ROOT:-}}"
: "${ANDROID_HOME:?Set ANDROID_HOME or ANDROID_SDK_ROOT to the prepared Android SDK}"
export ANDROID_HOME
: "${CU_QA_CHROMIUM:?Set CU_QA_CHROMIUM to the prepared Chromium binary for intercepted synthetic fixtures}"
scratch="$(mktemp -d "${TMPDIR:-/tmp}/cu-lifecycle-qa.XXXXXXXX")"
trap 'rm -rf -- "$scratch"' EXIT
export CU_POST_LOGIN_QA_WIRES="$scratch/wires"
: "${CU_QA_ROUND_RECEIPTS:=$scratch/sqlite-receipts}"
export CU_QA_ROUND_RECEIPTS
export PYTHONDONTWRITEBYTECODE=1
python3 "$app/qa/browser_cuims_sections.py" --chromium "$CU_QA_CHROMIUM" --wire-dir "$CU_POST_LOGIN_QA_WIRES"
python3 "$app/qa/browser_cuims_staged_sections.py" --chromium "$CU_QA_CHROMIUM" --profile-generic --wire-dir "$CU_POST_LOGIN_QA_WIRES"
python3 "$app/qa/browser_cuims_profile_chain.py" --chromium "$CU_QA_CHROMIUM" --wire-dir "$CU_POST_LOGIN_QA_WIRES"
(cd "$app"; cargo build --offline --locked --lib --features host-jni-qa --message-format=json) > "$scratch/host.jsonl"
CU_ROBOLECTRIC_JNI_DIR="$(python3 - "$scratch/host.jsonl" <<'PY'
import json, pathlib, sys
out=[pathlib.Path(f) for line in open(sys.argv[1]) for f in json.loads(line).get("filenames",[]) if f.endswith(("libcu_portal.so","libcu_portal.dylib"))]
if len(out)!=1 or not out[0].is_file(): raise SystemExit("Missing a unique real host JNI library")
print(out[0].resolve().parent)
PY
)"
export CU_ROBOLECTRIC_JNI_DIR
export CU_WEBKIT_JNI_ROOT="$scratch/no-android-libs" CU_WEBKIT_GRADLE_OUT="${CU_QA_GRADLE_OUTPUT:-$scratch/gradle-out}"
mkdir "$CU_WEBKIT_JNI_ROOT"
"$CU_ANDROID_GRADLE" --offline --no-daemon --max-workers=2 --project-cache-dir "$scratch/project-cache" \
 -p "$app/android/webkit-preview" -PcuHostLifecycleQA testDebugUnitTest --tests '*ActivityLifecycleTest*' --tests '*PrivacyBiometricMenuTest*' --tests '*SyncActionLinksTest*' --tests '*ForecastExitTest*' --tests '*AcademicClearControllerTest*' --tests '*UiSoundSettingsTest*' --tests '*PostLoginSyncHandoffTest*'
python3 - "$CU_WEBKIT_GRADLE_OUT" <<'PY'
import sys, pathlib, xml.etree.ElementTree as ET
expected={
 "PostLoginSyncHandoffTest": {"unexpectedUnknownPathAuthRedirectIsRevealedWithoutRestartingSync","officialSignInIsVisibleAndNonAuthNavigationIsCoveredBeforeCommit","sameUrlAuthClassifierRestoresOfficialSignInUnderCover","delayedInitialProfileIdentityBeyondOldCutoffStartsVerifiedCapture","initialProfileCallbackAfterDeadlineCannotStartCapture","initialProfileGrantRevocationRejectsPendingIdentityCallback","delayedReturnedProfileAndFinalConfirmStillRequireFreshIdentity","returnedProfileCallbackAfterDeadlineCannotPromoteOrSave","finalSaveIdentityCallbackAfterDeadlineCannotConsumePermit","finalProfileSignInRestoresOfficialPageAndDiscardsPendingData","sameUrlSignInWatchLastsPastTwoMinutesWithinForegroundLease","firstLoginAutomaticallyStagesTwelveWithoutWriteUntilFreshIdentity","changedUidAfterDashboardProofCannotStageOrSave","lockStopsPendingDashboardProofBeforeAnyAcademicRead","sameUrlSignInDomChangeStartsPreviewWithoutNewNavigation","staticLinkAndPartialSectionsStillSaveOnlyAfterFreshProof","uidlessDashboardRecoversThroughOneObservedProfileThenSavesAndReturns","noObservedProfileLinkStopsWithoutGuessingOrLooping","ambiguousProfileDiscoveryStopsWithoutNavigation","foreignProfileProofIsRejectedByNativeGate","changedFreshProfileLinkCannotNavigate","profilePageWithoutUidStopsWithoutASecondProfileAttempt","profileSignInNeverBootstrapsAgainOrCapturesAcademics","profileConflictingIdentityCannotStageOrSave","changedAccountAfterProfileIdentityNeverSavesSections","wrongProfileAccountCannotOverwriteExistingPrivateRegistry","signInWhileDiscoveringProfileIsTerminal","hiddenFreshProfileLinkCannotUseEarlierVisibleProof","staleDiscoveryCallbackAfterNewDocumentCannotNavigate","lockDuringProfileDiscoveryCannotNavigateOrReadAcademics","unexpectedProfileRedirectCannotStageOrSave","timedOutProfileDiscoveryNeverNavigatesFromLateCallback","uidlessAcademicPagesWaitForOriginalProfileProofBeforeSaveAndReturn","changedUidOnFinalProfileDiscardsEveryProvisionalSection","missingUidOnFinalProfileNeverSavesProvisionalSections","unexpectedFinalProfileCommitCannotPromotePendingRows","lockDuringFinalProfileIdentityDiscardsProvisionalRows","explicitWrongAccountOnUidlessChainStopsWithoutWrites","signInOnUidlessAcademicPageStopsWithoutSave","staleAcademicCaptureAfterUnexpectedNavigationCannotSave","directVerifiedProfileStartsTheSameBoundChainWithoutBootstrapNavigation","profileCommitWithoutNewDocumentEpochCannotAuthenticate","matchingUnqualifiedUidRemainsProvisionalAndContinues","wrongUnqualifiedUidCaptureCannotHideBehindProvisionalStatus","wrongUnqualifiedUidLinkCannotNavigateTheChain","unavailableProfileChainSectionSkipsWithoutInventingSavedRows"},
 "ActivityLifecycleTest": {"packagedCaptureScriptsFitBoundAndLoadVerbatim","privateStartupWaitsReadsRegistryAndNeverShowsSavedRowsBeforeUnlock","onlyNativeConfirmedReceiptCanMarkSuccessfulSectionSave","backCancelsReviewBeforeClosingEitherKindOfOfficialPane"},
 "PrivacyBiometricMenuTest": {"hidesEnableWithoutStrongCapabilityButKeepsDisableAndAccountCommands","typedStrongAlternativeChangesOnlyAfterActualCurrentPinConfirmation"},
 "SyncActionLinksTest": {"protectedSettingsAndSyncOfferOfficialEntryAndRedactedCopyButNotPaste"},
 "ForecastExitTest": {"forgedManualRoutesCannotReplacePrivateWorkspaceOrOpenAnEditor"},
 "UiSoundSettingsTest": {"interfaceSoundsAreOptInAndOnlyCommitFromAnOwnedSettingsGesture"},
 "AcademicClearControllerTest": {"showingReviewAndTappingAfterLeaseRevocationNeverWrites","malformedScopedPreviewIsCancelledWithoutShowingAConfirmation"}}
for cls,names in expected.items():
 files=list(pathlib.Path(sys.argv[1]).glob(f"test-results/testDebugUnitTest/TEST-*.{cls}.xml"))
 if len(files)!=1: raise SystemExit(f"No unique fresh report for {cls}")
 suite=ET.parse(files[0]).getroot()
 if (suite.get("tests")!=str(len(names)) or {case.get("name") for case in suite.findall("testcase")}!=names
      or any(int(suite.get(k,0)) for k in ("errors","failures","skipped"))):
  raise SystemExit(f"Incomplete or failing simulated Android acceptance: {cls}")
print("Simulated Android API 34: 57 named Activity and secure-sheet scenarios passed. No physical phone or live CUIMS.")
PY

python3 "$app/android/qa/robolectric/verify_post_login_receipts.py" "$CU_QA_ROUND_RECEIPTS"
