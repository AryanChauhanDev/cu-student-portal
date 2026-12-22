package com.aryan.custudentportal.rustpreview;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.MessageDigest;
import java.util.Map;
import java.util.TreeMap;
import java.util.HexFormat;

/** Host fixture only; the OS credential-success callback is simulated. Not packaged in Android. */
public final class MainActivity {
    private static native long nativeNewAttendanceSession();
    private static native void nativeEndAttendanceSession(long session);
    private static native String nativeReviewAttendance(long session, String candidateJson, String authoritativeOrigin, long generation);
    private static native String nativeCommitAttendance(long session, String freshJson, String authoritativeOrigin, String noBackupDir, long generation);

    private static native long nativeNewOfflineSession();
    private static native void nativeEndOfflineSession(long session);
    private static native long nativeRequestOfflineUnlock(long session);
    private static native boolean nativeAcceptVerifiedUnlock(long session, long challenge, String noBackupDir);
    private static native void nativeLockOffline(long session);
    private static native long nativeOfflineLeaseRemainingMillis(long session);
    private static native String nativeOfflineHtml(long session, String route, String noBackupDir);

    private static final String ORIGIN = "https://students.cuchd.in";
    private static final String UID_A = "QAFIXTURE001";
    private static final String UID_B = "QAFIXTURE002";
    private static int assertions;

    private static void yes(boolean condition, String label) {
        assertions++;
        if (!condition) throw new AssertionError(label);
    }
    private static boolean contains(String text, String part) {
        return text != null && text.contains(part);
    }
    private static Path folder(Path base, String name) throws Exception {
        return Files.createDirectory(base.resolve(name),
                PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
    }
    private static void noFiles(Path dir, String label) throws Exception {
        try (var all = Files.list(dir)) { yes(all.findAny().isEmpty(), label); }
    }
    private static Map<String, String> disk(Path dir) throws Exception {
        Map<String,String> out = new TreeMap<>();
        try (var stream = Files.walk(dir)) {
            for (Path file : stream.filter(Files::isRegularFile).toList()) {
                if (Files.isSymbolicLink(file)) throw new AssertionError("unexpected linked fixture artifact");
                out.put(dir.relativize(file).toString(), HexFormat.of().formatHex(
                    MessageDigest.getInstance("SHA-256").digest(Files.readAllBytes(file))));
            }
        }
        return out;
    }
    private static void seed(Path root, String first, String fresh) {
        long id = nativeNewAttendanceSession();
        try {
            yes(id > 0, "manual seed session");
            yes(contains(nativeReviewAttendance(id, first, ORIGIN, 17), "Preview only"),
                "saved fixture derives from actual attendance review implementation");
            yes(contains(nativeCommitAttendance(id, fresh, ORIGIN, root.toString(), 17),
                         "Confirmed local save: 2 of 2 reviewed rows."), "real JNI and SQLite seed");
        } finally { nativeEndAttendanceSession(id); }
    }
    private static long session() {
        long id = nativeNewOfflineSession();
        yes(id > 0, "native offline handle");
        return id;
    }
    private static long prompt(long id) {
        long token = nativeRequestOfflineUnlock(id);
        yes(token > 0, "a new opaque credential-window challenge");
        yes(nativeOfflineLeaseRemainingMillis(id) == 0, "request by itself cannot read local data");
        return token;
    }
    private static void deny(long id, Path root, String why) {
        yes(nativeOfflineHtml(id, "home", root.toString()) == null, why);
    }
    private static void explicitlyConfigureFixturePolicy(Path root) {
        long id=session();
        try {
            long token=prompt(id);
            yes(!nativeAcceptVerifiedUnlock(id,token,root.toString()),"missing policy is not implicitly admitted");
            yes(NativePinPrompt.explicitlyChooseSystemOnlyAfterVerifiedFixtureChallenge(id,token,root.toString()),
                "explicit setup opt-out under same synthetic OS proof");
            nativeLockOffline(id);
        } finally { nativeEndOfflineSession(id); }
    }
    private static void unlock(long id, Path root) {
        // Simulates an Android success callback for an already locally verified
        // system credential. This host test does not perform authentication.
        long token = prompt(id);
        yes(nativeAcceptVerifiedUnlock(id, token, root.toString()), "simulated bound system-success accepted");
        long left = nativeOfflineLeaseRemainingMillis(id);
        yes(left > 0 && left <= 60_000, "positive bounded read lease after accepted callback");
    }
    private static void visible(long id, Path root, String route, String expected) {
        String view = nativeOfflineHtml(id, route, root.toString());
        yes(contains(view, expected), "read actual expected fixture rows from " + route);
        yes(!contains(view, UID_A) && !contains(view, UID_B) && !contains(view, "PRIVATE_SYNTHETIC_CELL"),
            "credential and unrelated source markers absent");
    }
    public static void main(String[] args) throws Exception {
        if (args.length != 6) throw new IllegalArgumentException(
            "library, sandbox, first capture, wrapped confirm capture, second-account capture, second wrapped capture");
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        Path base = Path.of(args[1]).toAbsolutePath();
        Path a = folder(base, "first");
        Path b = folder(base, "different");
        Path empty = folder(base, "unbound");
        seed(a, Files.readString(Path.of(args[2])), Files.readString(Path.of(args[3])));
        seed(b, Files.readString(Path.of(args[4])), Files.readString(Path.of(args[5])));
        explicitlyConfigureFixturePolicy(a);
        explicitlyConfigureFixturePolicy(b);
        Map<String, String> beforeA = disk(a);
        Map<String, String> beforeB = disk(b);

        long one = session(), other = session(), freshProcessScope = 0;
        boolean subjectsRouteRendersLiveStore;
        try {
            deny(one, a, "cannot read an actual existing SQLite subject before unlock");
            yes(!nativeAcceptVerifiedUnlock(one, 0, a.toString()), "no manufactured challenge unlock");
            long unused = prompt(one);
            deny(one, a, "pending challenge must not expose records");
            long current = prompt(one);
            yes(current != unused, "each prompt supersedes a previous callback");
            yes(!nativeAcceptVerifiedUnlock(one, unused, a.toString()), "previous prompt callback rejected");
            deny(one, a, "stale callback did not expose data");

            long somebody = prompt(other);
            long ours = prompt(one);
            yes(somebody != ours, "unique per-Activity prompt identities");
            yes(!nativeAcceptVerifiedUnlock(one, somebody, a.toString()), "cannot complete using other Activity token");
            deny(one, a, "wrong Activity callback remains locked");
            yes(!nativeAcceptVerifiedUnlock(one, ours, a.toString()), "mismatch consumed old pending attempt");

            long noAccount = prompt(other);
            yes(!nativeAcceptVerifiedUnlock(other, noAccount, empty.toString()), "credential success without account/database fails");
            deny(other, empty, "unbound account stays inaccessible");
            noFiles(empty, "read/unlock did not create an account or store");
            unlock(one, a);
            visible(one, a, "home", "Synthetic Art");
            String subjects = nativeOfflineHtml(one, "subjects", a.toString());
            subjectsRouteRendersLiveStore = contains(subjects, "Synthetic Art")
                && contains(subjects, "Synthetic Science");
            if (subjects != null) {
                yes(!contains(subjects, UID_A) && !contains(subjects, UID_B),
                    "no UID leak from the subjects route");
            }
            String marks = nativeOfflineHtml(one, "marks", a.toString());
            yes(contains(marks, "2 saved subjects · 0 saved exams") &&
                contains(marks, "<summary>Synthetic Art · 0 saved exams</summary><p>Marks unavailable.</p>") &&
                contains(marks, "<summary>Synthetic Science · 0 saved exams</summary><p>Marks unavailable.</p>"),
                "Marks shows the subject roster but has no saved exams");
            yes(contains(marks, "Marks unavailable on this device.") && !contains(marks, "Subject marks radar"),
                "missing assessment evidence is shown as unavailable, without a radar or invented scores");
            yes(!contains(marks, "8 / 10") && !contains(marks, "0 / 5") &&
                !contains(marks, "8/10") && !contains(marks, "0/5"),
                "attendance-only counts are not exposed or treated as marks");
            yes(!contains(marks, UID_A) && !contains(marks, UID_B),
                "no UID leak from the marks route");
            yes(nativeOfflineHtml(one, "portal:students", a.toString()) == null, "academic lease cannot open a web route");
            yes(nativeOfflineHtml(one, "home", b.toString()) == null, "cannot reuse unlocked handle with different account directory");
            deny(one, a, "mismatched location revoked previous lease too");

            unlock(one, a);
            nativeLockOffline(one);
            deny(one, a, "explicit Lock clears local proof");
            long fromBackground = prompt(one);
            nativeLockOffline(one);
            yes(!nativeAcceptVerifiedUnlock(one, fromBackground, a.toString()), "late simulated verification after lock is invalid");
            deny(one, a, "dismissed prompt does not leak local data");

            unlock(one, a);
            nativeEndOfflineSession(one);
            deny(one, a, "destroyed Activity handle cannot read");
            yes(nativeRequestOfflineUnlock(one) == 0, "destroyed handle cannot create prompt");
            freshProcessScope = session();
            deny(freshProcessScope, a, "new Activity starts locked despite existing saved records");
            unlock(freshProcessScope, a);
            visible(freshProcessScope, a, "home", "Synthetic Science");
        } finally {
            nativeEndOfflineSession(one);
            nativeEndOfflineSession(other);
            if (freshProcessScope != 0) nativeEndOfflineSession(freshProcessScope);
        }
        Map<String,String> afterA = disk(a);
        int sidecars = 0;
        for (String entry : new java.util.TreeSet<>(afterA.keySet())) {
            if (!beforeA.containsKey(entry)
                    && entry.matches("academic-[0-9a-f]{32}\\.db-(shm|wal)")) {
                if (entry.endsWith("-wal")) {
                    yes(Files.size(a.resolve(entry)) == 0, "read-only SQLite WAL sidecar contains no frames");
                }
                afterA.remove(entry);
                sidecars++;
            }
        }
        yes(afterA.equals(beforeA), "first persistent academic database and registry byte-identical across offline reads");
        yes(disk(b).equals(beforeB), "other account database and registry byte-identical");
        noFiles(empty, "no account or files spawned by failed unlock");
        System.out.println("OfflineSessionJni: " + assertions + " checks passed; subjects="
            + subjectsRouteRendersLiveStore + "; sqlite-sidecars=" + sidecars);
    }
}
