package com.aryan.custudentportal.rustpreview;

import java.util.concurrent.CountDownLatch;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicInteger;
import java.util.concurrent.atomic.AtomicReference;

/** Desktop JVM test of the real callback gate: no Android, network or personal data. */
public final class AttendanceReviewGateTest {
    private static final String ORIGIN = "https://students.cuchd.in";
    private static final String PAGE = ORIGIN + "/fixtures/attendance";
    private static final String NEXT = ORIGIN + "/fixtures/another-attendance";
    private static final String FAKE_WIRE = "SYNTHETIC_CAPTURE_ONLY";
    private static final String FAKE_DIR = "/synthetic-no-backup";
    private static final AtomicInteger checks = new AtomicInteger();

    private static void yes(boolean good, String what) {
        checks.incrementAndGet();
        if (!good) throw new AssertionError(what);
    }

    private static class NativeStub implements AttendanceReviewGate.NativeAccess {
        int previews;
        int confirms;
        int invalidations;
        int ends;

        public void invalidate(long session) { invalidations++; }
        public void end(long session) { ends++; }

        public String preview(long session, String wire, String origin, long generation) {
            yes(session > 0 && generation > 0 && ORIGIN.equals(origin) && FAKE_WIRE.equals(wire),
                "preview binding must be a valid synthetic operation");
            previews++;
            return "fixture preview";
        }

        public String confirm(long session, String wire, String origin, String dir, long generation) {
            yes(session > 0 && generation > 0 && ORIGIN.equals(origin) && FAKE_WIRE.equals(wire)
                && FAKE_DIR.equals(dir), "confirmation passes the same verified binding and no-backup path");
            confirms++;
            return "fixture save receipt";
        }
    }

    private static final class Fixture {
        final Object pane = new Object();
        final NativeStub stub;
        final AttendanceReviewGate gate;

        Fixture() { this(new NativeStub()); }

        Fixture(NativeStub stub) {
            this.stub = stub;
            gate = new AttendanceReviewGate(stub);
            gate.open(pane, 100, true);
        }

        void ready(String url) {
            gate.started(pane, url);
            gate.visible(pane, url);
        }

        AttendanceReviewGate.Ticket review(String url) {
            AttendanceReviewGate.Ticket ticket = gate.beginReview(pane, url);
            yes(ticket != null && gate.reading(ticket, pane, url), "explicit review must get a live capture ticket");
            yes("fixture preview".equals(gate.preview(ticket, FAKE_WIRE)), "show native reviewed fixture");
            yes(gate.showPreview(ticket, pane, url), "review remains bound to the matching pane and document");
            return ticket;
        }

        AttendanceReviewGate.Ticket confirming(String url) {
            review(url);
            AttendanceReviewGate.Ticket ticket = gate.beginConfirm(pane, url);
            yes(ticket != null && gate.confirming(ticket, pane, url), "explicit Save gets a fresh request");
            return ticket;
        }
    }

    private static void beforePageCommit() {
        Fixture f = new Fixture();
        yes(f.gate.beginReview(f.pane, PAGE) == null, "pane creation is not a visible committed page");
        f.gate.started(f.pane, PAGE);
        f.gate.visible(f.pane, NEXT);
        yes(!f.gate.canReview(f.pane, PAGE), "commit callback for another exact URL cannot arm review");
        f.gate.visible(new Object(), PAGE);
        yes(!f.gate.canReview(f.pane, PAGE), "commit callback on another pane cannot arm review");
        f.gate.visible(f.pane, PAGE);
        yes(f.gate.canReview(f.pane, PAGE), "matching official page can be reviewed");
        yes(!f.gate.canReview(f.pane, PAGE + "?class=1"), "same origin but different URL is a different document");
        yes(f.gate.beginConfirm(f.pane, PAGE) == null, "cannot save before a review");
        f.ready("https://fixture.invalid/attendance");
        yes(!f.gate.canReview(f.pane, "https://fixture.invalid/attendance"), "off-origin page cannot be reviewed");
        yes(f.stub.previews == 0 && f.stub.confirms == 0, "unarmed inputs did not call native capture/save");
    }

    private static void oneUseAndNoImplicitSave() {
        Fixture f = new Fixture();
        f.ready(PAGE);
        AttendanceReviewGate.Ticket preview = f.review(PAGE);
        yes(f.stub.confirms == 0 && f.stub.previews == 1, "opening review does not save");
        yes(!f.gate.showPreview(preview, f.pane, NEXT), "visible other page cannot use old panel");
        yes(!f.gate.showPreview(preview, new Object(), PAGE), "another pane cannot use old panel");
        yes(f.gate.preview(preview, FAKE_WIRE) == null, "the review callback can be consumed only once");
        AttendanceReviewGate.Ticket confirm = f.gate.beginConfirm(f.pane, PAGE);
        yes(confirm != null && f.gate.confirming(confirm, f.pane, PAGE), "save must request confirmation");
        yes(f.gate.beginConfirm(f.pane, PAGE) == null, "Save button can't duplicate the in-flight request");
        yes(!f.gate.confirming(confirm, f.pane, NEXT), "recapture validates exact URL");
        yes(!f.gate.confirming(preview, f.pane, PAGE), "review ticket is not authority to finish a Save");
        yes(f.gate.confirm(preview, FAKE_WIRE, FAKE_DIR) == null, "old review callback cannot consume fresh Save ticket");
        yes("fixture save receipt".equals(f.gate.confirm(confirm, FAKE_WIRE, FAKE_DIR)), "matched confirmation saved");
        yes(f.gate.showResult(confirm, f.pane, PAGE), "receipt belongs to the same page");
        yes(f.gate.confirm(confirm, FAKE_WIRE, FAKE_DIR) == null, "confirmation is consumed after saving");
        yes(f.stub.confirms == 1 && !f.gate.hasPending(), "one native save; no latent authorization");
    }

    private static void navigationReloadAndHistory() {
        Fixture f = new Fixture();
        f.ready(PAGE);
        AttendanceReviewGate.Ticket pending = f.confirming(PAGE);
        f.gate.started(f.pane, NEXT);
        yes(!f.gate.confirming(pending, f.pane, PAGE), "navigation invalidated the old callback");
        yes(f.gate.confirm(pending, FAKE_WIRE, FAKE_DIR) == null, "late old callback must not save");
        yes(!f.gate.canReview(f.pane, NEXT), "new page must be visibly committed");
        f.gate.visible(f.pane, NEXT);
        pending = f.confirming(NEXT);
        yes(f.gate.historyMoved(f.pane, PAGE, false), "same-origin SPA history creates new generation");
        yes(!f.gate.confirming(pending, f.pane, NEXT), "SPA history invalidates pending save");
        yes(f.gate.confirm(pending, FAKE_WIRE, FAKE_DIR) == null, "late old SPA callback did not save");
        pending = f.confirming(PAGE);
        yes(f.gate.historyMoved(f.pane, PAGE, true), "reload is new even if URL is unchanged");
        yes(!f.gate.canReview(f.pane, PAGE), "reload must commit again before capture");
        yes(f.gate.confirm(pending, FAKE_WIRE, FAKE_DIR) == null, "same-URL reload invalidates pending save");
        f.gate.visible(f.pane, PAGE);
        yes(f.gate.canReview(f.pane, PAGE) && f.stub.confirms == 0, "fresh committed document can be reviewed");
    }

    private static void backgroundCancelAndTeardown() {
        Fixture f = new Fixture();
        f.ready(PAGE);
        AttendanceReviewGate.Ticket pending = f.confirming(PAGE);
        f.gate.foreground(false);
        yes(!f.gate.canReview(f.pane, PAGE), "background blocks review");
        yes(f.gate.confirm(pending, FAKE_WIRE, FAKE_DIR) == null, "background invalidates the callback");
        f.gate.foreground(true);
        yes(!f.gate.canConfirm(f.pane, PAGE), "returning cannot resurrect prior approval");
        pending = f.confirming(PAGE);
        f.gate.cancel();
        yes(f.gate.confirm(pending, FAKE_WIRE, FAKE_DIR) == null, "cancel discards pending save");
        yes(f.gate.canReview(f.pane, PAGE), "a new explicit review is available");
        pending = f.confirming(PAGE);
        f.gate.close();
        yes(f.gate.confirm(pending, FAKE_WIRE, FAKE_DIR) == null, "closed pane cannot write from callbacks");
        yes(f.stub.ends == 1 && !f.gate.canReview(f.pane, PAGE), "teardown ends native session once");
        yes(f.stub.confirms == 0 && f.stub.invalidations >= 3, "terminal paths invalidated authorization without a save");
    }

    private static void replacedPaneCannotConsumeOldTicket() {
        Fixture f = new Fixture();
        f.ready(PAGE);
        AttendanceReviewGate.Ticket old = f.gate.beginReview(f.pane, PAGE);
        yes(old != null, "old pane staged a capture request");
        Object replacement = new Object();
        f.gate.open(replacement, 101, true);
        f.gate.started(replacement, PAGE);
        f.gate.visible(replacement, PAGE);
        AttendanceReviewGate.Ticket next = f.gate.beginReview(replacement, PAGE);
        yes(next != null && !f.gate.reading(old, f.pane, PAGE), "old session/pane cannot read in the new session");
        yes(f.gate.preview(old, FAKE_WIRE) == null, "no native call for a stale old-pane ticket");
        yes(f.stub.ends == 1 && f.stub.previews == 0, "replacing pane ends old session");
        yes("fixture preview".equals(f.gate.preview(next, FAKE_WIRE)), "new ticket can still review");
        yes(f.stub.previews == 1 && f.stub.confirms == 0, "replacement preview did not save implicitly");
    }

    private static void cancelWhileNativeSaveIsInFlight() throws InterruptedException {
        CountDownLatch enteredNative = new CountDownLatch(1);
        CountDownLatch releaseNative = new CountDownLatch(1);
        CountDownLatch cancelReturned = new CountDownLatch(1);
        NativeStub delayed = new NativeStub() {
            @Override public String confirm(long session, String wire, String origin, String dir, long generation) {
                String receipt = super.confirm(session, wire, origin, dir, generation);
                enteredNative.countDown();
                try {
                    if (!releaseNative.await(5, TimeUnit.SECONDS)) {
                        throw new AssertionError("fixture never resumed its synthetic native call");
                    }
                } catch (InterruptedException e) {
                    throw new AssertionError(e);
                }
                return receipt;
            }
        };
        Fixture f = new Fixture(delayed);
        f.ready(PAGE);
        AttendanceReviewGate.Ticket approved = f.confirming(PAGE);
        AtomicReference<String> outcome = new AtomicReference<>();
        AtomicReference<Throwable> failure = new AtomicReference<>();
        Thread worker = new Thread(() -> {
            try {
                outcome.set(f.gate.confirm(approved, FAKE_WIRE, FAKE_DIR));
            } catch (Throwable error) {
                failure.set(error);
            }
        }, "synthetic-native-save");
        Thread navigation = new Thread(() -> {
            f.gate.cancel();
            cancelReturned.countDown();
        }, "synthetic-cancel");
        worker.start();
        try {
            yes(enteredNative.await(2, TimeUnit.SECONDS), "explicit Save entered the bounded native transaction");
            navigation.start();
            yes(cancelReturned.await(2, TimeUnit.SECONDS), "cancel did not block behind an in-flight native write");
            yes(!f.gate.hasPending(), "navigation drops the stale panel immediately");
            yes(f.gate.confirm(approved, FAKE_WIRE, FAKE_DIR) == null,
                "neither in-flight nor stale ticket starts a duplicate native transaction");
        } finally {
            releaseNative.countDown();
            worker.join(2_000);
            navigation.join(2_000);
        }
        yes(!worker.isAlive() && !navigation.isAlive() && failure.get() == null, "both synthetic threads completed");
        yes(outcome.get() == null && !f.gate.showResult(approved, f.pane, PAGE),
            "late native receipt suppressed after navigation");
        yes(delayed.confirms == 1, "the already-authorized in-flight save is not replayed or claimed rolled back");
    }

    public static void main(String[] args) throws InterruptedException {
        beforePageCommit();
        oneUseAndNoImplicitSave();
        navigationReloadAndHistory();
        backgroundCancelAndTeardown();
        replacedPaneCannotConsumeOldTicket();
        cancelWhileNativeSaveIsInFlight();
        System.out.println("AttendanceReviewGateTest: " + checks + " checks passed");
    }
}
