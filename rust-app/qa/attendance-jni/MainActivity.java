package com.aryan.custudentportal.rustpreview;

import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.util.stream.Stream;

/**
 * Desktop fixture class matching the Android JNI package and declarations only.
 * Build separately from Android; never add this class to the APK.
 */
public final class MainActivity {
    private static native long nativeNewAttendanceSession();
    private static native void nativeEndAttendanceSession(long session);
    private static native void nativeInvalidateAttendanceReview(long session);
    private static native String nativeReviewAttendance(long session, String candidateJson, String authoritativeOrigin,
                                                        long generation);
    private static native String nativeCommitAttendance(long session, String freshJson, String authoritativeOrigin,
                                                        String noBackupDir, long generation);

    private static final String ORIGIN = "https://students.cuchd.in";
    private static final String ANOTHER_ORIGIN = "https://uims.cuchd.in";
    private static final String UID_A = "QAFIXTURE001";
    private static final String UID_B = "QAFIXTURE002";
    private static final long REV = 17;
    private static int assertions;

    private static void yes(boolean condition, String label) {
        assertions++;
        if (!condition) throw new AssertionError(label);
    }

    private static boolean contains(String text, String part) {
        return text != null && text.contains(part);
    }

    private static Path privateDir(Path path) throws Exception {
        return Files.createDirectory(path, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rwx------")));
    }

    private static void noFile(Path directory, String label) throws Exception {
        try (Stream<Path> contents = Files.list(directory)) {
            yes(contents.findAny().isEmpty(), label);
        }
    }

    private static void showsNoSave(String page, String label) {
        yes(!contains(page, "Confirmed local save"), label);
    }

    private static void excludesIdentity(String page) {
        yes(page != null && !page.contains(UID_A) && !page.contains(UID_B), "native UI never exposes synthetic UID");
        yes(!page.contains("PRIVATE_SYNTHETIC_CELL"), "native UI does not echo an unrelated portal cell");
    }

    private static long session() {
        long id = nativeNewAttendanceSession();
        yes(id > 0, "native session allocated");
        return id;
    }

    private static void reviewed(long id, String wire) {
        String page = nativeReviewAttendance(id, wire, ORIGIN, REV);
        yes(contains(page, "Preview only. Nothing has been saved"), "native review is not a save receipt");
        yes(contains(page, "Synthetic Art") && contains(page, "Synthetic Science"), "native review renders scoped synthetic rows");
        excludesIdentity(page);
    }

    private static String commit(long id, String wire, String origin, long revision, Path location) {
        return nativeCommitAttendance(id, wire, origin, location.toString(), revision);
    }

    private static void staleCase(Path base, String name, String first, String changed, String origin, long revision)
            throws Exception {
        Path folder = privateDir(base.resolve(name));
        long id = session();
        try {
            reviewed(id, first);
            noFile(folder, name + ": staging did not touch storage");
            String denied = commit(id, changed, origin, revision, folder);
            showsNoSave(denied, name + ": stale capture did not save");
            yes(contains(denied, "review expired"), name + ": honest retry-required result");
            excludesIdentity(denied);
            showsNoSave(commit(id, first, ORIGIN, REV, folder), name + ": failure consumed staged review");
            noFile(folder, name + ": no identity, SQLite or receipt created");
        } finally { nativeEndAttendanceSession(id); }
    }

    public static void main(String[] args) throws Exception {
        if (args.length != 6) throw new IllegalArgumentException(
            "Expected library, sandbox, initial capture, fresh wrapped capture, changed row, changed account");
        System.load(Path.of(args[0]).toAbsolutePath().toString());
        Path base = Path.of(args[1]).toAbsolutePath();
        String first = Files.readString(Path.of(args[2]));
        String freshWrapped = Files.readString(Path.of(args[3]));
        String altered = Files.readString(Path.of(args[4]));
        String other = Files.readString(Path.of(args[5]));

        Path saved = privateDir(base.resolve("saved"));
        long good = session();
        try {
            showsNoSave(commit(good, freshWrapped, ORIGIN, REV, saved), "commit before review is denied");
            reviewed(good, first);
            noFile(saved, "review did not create aliases or modify SQLite");
            String receipt = commit(good, freshWrapped, ORIGIN, REV, saved);
            yes(contains(receipt, "Confirmed local save: 2 of 2 reviewed rows."), "correct explicit receipt after fresh match");
            yes(!contains(receipt, "Synthetic Art") && !contains(receipt, "Synthetic Science"),
                "outcome displays counts without academic row contents");
            excludesIdentity(receipt);
            showsNoSave(commit(good, freshWrapped, ORIGIN, REV, saved), "commit cannot replay");
        } finally { nativeEndAttendanceSession(good); }

        staleCase(base, "edited", first, altered, ORIGIN, REV);
        staleCase(base, "other_account", first, other, ORIGIN, REV);
        staleCase(base, "next_generation", first, freshWrapped, ORIGIN, REV + 1);
        staleCase(base, "other_origin", first, freshWrapped, ANOTHER_ORIGIN, REV);

        Path cancelled = privateDir(base.resolve("cancelled"));
        long id = session();
        try {
            reviewed(id, first);
            nativeInvalidateAttendanceReview(id);
            showsNoSave(commit(id, first, ORIGIN, REV, cancelled), "cancel/background invalidates pending review");
            noFile(cancelled, "invalidation leaves no local state");
        } finally { nativeEndAttendanceSession(id); }

        Path closed = privateDir(base.resolve("closed"));
        long old = session();
        reviewed(old, first);
        nativeEndAttendanceSession(old);
        yes(commit(old, first, ORIGIN, REV, closed) == null, "closed session cannot accept a late callback");
        long next = session();
        try {
            yes(next != old, "replacement has a distinct native identity");
            showsNoSave(commit(next, first, ORIGIN, REV, closed), "new session cannot inherit destroyed review");
            noFile(closed, "destroy/recreate leaves no local state");
        } finally { nativeEndAttendanceSession(next); }
        System.out.println("AttendanceJniHost: " + assertions + " checks passed");
    }
}
