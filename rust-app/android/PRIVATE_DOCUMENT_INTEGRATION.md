# Account-bound system picker integration

The controller is native Android-only, not a page bridge. Expose only named,
gesture-required Settings/ID-card actions on the trusted local document, and
only when all host callbacks are implemented. No browser can supply a
filesystem path, URI, student UID, verification callback, or JNI handle.

Activity hooks (in the app's platform package):

1. Create one `PrivateDocumentController(this, host)` per Activity.
   `start(PrivateDocumentGuard.EXPORT/IMPORT/LEGACY_IMPORT/PHOTO)` only from an
   authenticated explicit button. For legacy import the separate positive
   confirmation must say plaintext/local import; no promotion to CUIMS data.
2. At the beginning of Activity.onActivityResult, return if
   `documents.onActivityResult(requestCode,resultCode,data)` consumed it.
   Keep the existing OS-credential result handler intact for the fresh unlock.
3. In the foreground/resume hook call `documents.onForeground()` after foreground
   admission is set. In onPause and onDestroy call `documents.onPause()` and
   `documents.onDestroy()`, respectively, in addition to the normal private lock.
   Do not keep the original authorization alive for the OS picker: it must expire.
4. `Host.pinAccountForPicker(oldHandle,operation,nonce)` binds a temporary native
   in-memory ticket to that account+operation+nonce *while the old handle is
   still valid*. Never derive the ticket from a typed student identifier.
   `Host.requireFreshSameAccount(ticket,nonce,cb)` must run a **new** successful
   system/PIN unlock. Before delivering a new handle, compare its verified
   active opaque account to the captured ticket. If the account switched,
   Activity died, the operation expired, or proof cannot be checked, abort.
   `leaseCurrent` and native calls also check foreground/epoch/expiry. Release
   the ticket on every terminal path. UI-thread ticket/presentation methods
   must not perform database or provider I/O. Use the app's bounded workers.
5. Wire worker-only host methods to the app's JNI wrappers with the OS-provided
   `getNoBackupFilesDir()` root, not a picker path:
   - exportEncrypted → `nativeExportEncryptedBackup(newHandle, root, char[])`
   - mergeSelected → `nativeImportAcademicBackup(newHandle, root, byte[], char[], explicitlyLegacy)`
   - saveReviewedPng → `nativeSaveReviewedPhoto(newHandle, root, reviewedPng)`.
   Export success is reported only after provider write/close; byte-for-byte
   readback is checked when a read grant exists and explicitly unavailable
   otherwise. A provider failure or cancellation can leave an empty or partial
   SAF document. Do not imply it was deleted or backed up successfully.

No persistent URI grants, document paths, original photo references, Bundle
state, credentials or personal data are used for diagnostics. The platform
keeps only the selected content URI in memory until this operation ends. A
selected photo is size/bounds checked, rotated, reduced to at most 96×96,
encoded into PNG and shown for explicit confirmation. Wider native limits
are independent validation, not a reason to skip this presentation.

Host evidence: standalone Java guard tests confirm one-use phase transitions,
fresh distinct same-account handle requirement, age/nonce checks, bounded
streams and exact readback failures; both Android classes compile against API
36 and pass D8 for minimum API 29. These checks do not establish live OS picker,
provider/credential callbacks, EXIF experience, or authenticated-device parity.
