package com.aryan.custudentportal.rustpreview;

/** Fake monotonic time and fake OS callbacks only. */
public final class OfflineUnlockGateTest {
    private static int assertions;
    private static void check(boolean ok, String what) {
        assertions++;
        if (!ok) throw new AssertionError(what);
    }

    private static OfflineUnlockGate.Ticket awaiting(OfflineUnlockGate gate, long t) {
        OfflineUnlockGate.Ticket attempt = gate.begin(t);
        check(attempt != null && gate.requesting(attempt, t), "explicit request");
        check(!gate.promptReady(attempt, 0, t + 1), "missing native challenge denied");
        check(gate.promptReady(attempt, 135L, t + 2), "current issued native challenge opens prompt");
        return attempt;
    }

    public static void main(String[] args) {
        OfflineUnlockGate gate = new OfflineUnlockGate();
        OfflineUnlockGate.Ticket first = awaiting(gate, 100);
        check(gate.begin(103) == null, "cannot overlap system prompts");
        check(gate.claim(first, true, 103)==null, "user tap or prompt display is not proof");
        check(!gate.publish(first, true, 103, 103, 60_000), "never publish a pre-auth lease");
        check(gate.openTicket(103) == null, "no private route while prompting");
        check(gate.pauseForOwnPrompt(first, 104), "only pending OS prompt survives pause");
        check(gate.osVerified(first,OfflineUnlockGate.Proof.ORDINARY,108), "first current success marks pending verified");
        check(!gate.osVerified(first,OfflineUnlockGate.Proof.ORDINARY,109), "replayed OS callback is discarded");
        check(gate.claim(first, false, 110)==null, "without foreground proof do not use challenge");
        OfflineUnlockGate.Claim ordinary=gate.claim(first,true,112);
        check(ordinary!=null && ordinary.challenge==135 && ordinary.proof==OfflineUnlockGate.Proof.ORDINARY,
                "exact ordinary challenge and proof consumed together once");
        check(gate.claim(first, true, 113)==null, "repeat native accept denied");
        check(!gate.publish(first, false, 120, 117, 60_000), "native success cannot show private background content");
        check(!gate.publish(first, true, 120, 121, 60_000), "future measurement denied");
        check(!gate.publish(first, true, 120, 118, 60_001), "native lease outside agreed cap denied");
        check(!gate.publish(first, true, 120, 118, 0), "zero native lease denied");
        check(gate.publish(first, true, 121, 118, 60_000), "accepted native live lease");
        check(gate.openTicket(122) == first, "current private route lease");
        check(gate.confine(first, 1_000, 990, 60_000) == 59_118, "refresh cannot slide deadline");
        check(gate.visible(first, 60_117), "valid before exact expiry");
        check(!gate.visible(first, 60_118), "exact expiry denies");
        check(gate.confine(first, 60_118, 60_118, 60_000) == 0, "late private HTML stays inaccessible");

        OfflineUnlockGate.Ticket second = awaiting(gate, 90_000);
        check(!gate.osVerified(first,OfflineUnlockGate.Proof.ORDINARY,90_003), "old OS result can't verify a new attempt");
        check(gate.osVerified(second,OfflineUnlockGate.Proof.ORDINARY,90_005) && gate.verified(second, 90_006), "fresh OS result");
        check(gate.claim(second, true, 95_005)==null, "verified result expires before delayed foreground");
        check(gate.openTicket(95_005) == null, "expired result has no private lease");
        gate.lock();
        OfflineUnlockGate.Ticket third = awaiting(gate, 100_000);
        check(gate.osVerified(third,OfflineUnlockGate.Proof.ORDINARY,100_005), "new live verifier");
        check(gate.claim(third, true, 100_007)!=null, "explicit valid third challenge");
        check(!gate.pauseForOwnPrompt(third, 100_009), "storage acceptance is not an OS-prompt pause");
        check(!gate.publish(third, true, 100_010, 100_010, 60_000), "late native success after pause rejected");
        OfflineUnlockGate.Ticket fourth = awaiting(gate, 110_000);
        check(gate.osVerified(fourth,OfflineUnlockGate.Proof.ORDINARY,110_002), "current approval");
        check(gate.claim(fourth, true, 110_003)!=null, "fresh challenge consumed");
        check(gate.publish(fourth, true, 110_005, 110_005, 60_000), "new private lease opened");
        check(gate.confine(fourth, 110_008, 110_006, 100) == 98, "earlier Rust expiry shortens Java lease");
        check(!gate.pauseForOwnPrompt(fourth, 110_010), "ordinary pause revokes private lease");
        check(!gate.visible(fourth, 110_011), "no private recovery from ordinary resume");
        gate.lock();
        check(gate.begin(Long.MAX_VALUE) == null, "deadline arithmetic cannot wrap into validity");

        gate.lock();
        OfflineUnlockGate.Ticket pin=awaiting(gate,120_000);
        check(!gate.beginAppPin(pin,120_003,60_000),"a local PIN can't begin before OS and native challenge");
        check(gate.osVerified(pin,OfflineUnlockGate.Proof.ORDINARY,120_004)&&gate.claim(pin,true,120_005)!=null,"PIN phase follows consumed OS ticket");
        check(!gate.beginAppPin(pin,120_006,60_001),"reject over-cap native PIN deadline");
        check(gate.beginAppPin(pin,120_006,60_000),"verified native PIN stage can last its bounded lifetime");
        check(gate.appPinPending(pin,165_007)&&gate.currentlyLive(pin,165_007),"legitimate PIN can outlive OS prompt window");
        check(!gate.publish(pin,false,165_008,165_008,500),"PIN still cannot publish when dialog/background owns focus");
        check(!gate.pauseForOwnPrompt(pin,165_009),"app PIN does not survive true background");
        check(!gate.publish(pin,true,165_011,165_009,500),"cancelled PIN cannot publish delayed native result");

        gate.lock();
        OfflineUnlockGate.Ticket strong=awaiting(gate,170_000);
        check(!gate.osVerified(strong,null,170_003),"untyped success cannot be promoted by the gate");
        check(gate.osVerified(strong,OfflineUnlockGate.Proof.VERIFIED_STRONG_BIOMETRIC,170_004),
                "only exact current OS callback records verified strong proof");
        check(!gate.osVerified(strong,OfflineUnlockGate.Proof.ORDINARY,170_005),"late result cannot overwrite a typed callback");
        OfflineUnlockGate.Claim typed=gate.claim(strong,true,170_006);
        check(typed!=null && typed.challenge==135 && typed.proof==OfflineUnlockGate.Proof.VERIFIED_STRONG_BIOMETRIC,
                "one current fresh challenge carries its verified strong result");
        check(gate.claim(strong,true,170_007)==null,"strong proof cannot be claimed twice");
        check(OfflineUnlockGate.Proof.fromStrongOrCredentialPrompt(29,2,2)==OfflineUnlockGate.Proof.ORDINARY,
                "API 29 never admits a typed strong result");
        check(OfflineUnlockGate.Proof.fromStrongOrCredentialPrompt(30,1,2)==OfflineUnlockGate.Proof.ORDINARY,
                "modern credential remains ordinary");
        check(OfflineUnlockGate.Proof.fromStrongOrCredentialPrompt(36,0,2)==OfflineUnlockGate.Proof.ORDINARY,
                "unknown modern authentication remains ordinary");
        check(OfflineUnlockGate.Proof.fromStrongOrCredentialPrompt(36,-1,2)==OfflineUnlockGate.Proof.ORDINARY,
                "unreadable authentication remains ordinary");
        check(OfflineUnlockGate.Proof.fromStrongOrCredentialPrompt(30,2,2)==OfflineUnlockGate.Proof.VERIFIED_STRONG_BIOMETRIC,
                "modern configured strong biometric result is typed");
        gate.lock();
        OfflineUnlockGate.Ticket noCarry=awaiting(gate,180_000);
        check(!gate.osVerified(strong,OfflineUnlockGate.Proof.VERIFIED_STRONG_BIOMETRIC,180_003)
                && gate.osVerified(noCarry,OfflineUnlockGate.Proof.ORDINARY,180_003),
                "retired strong callback cannot upgrade a new ordinary challenge");
        check(gate.claim(noCarry,true,180_004).proof==OfflineUnlockGate.Proof.ORDINARY,
                "new challenge carries only its own ordinary callback");

        String base = OriginPolicy.APP_BASE;
        check(OriginPolicy.offlineUnlockAction(base + "offline/unlock"), "exact public unlock entry");
        check(!OriginPolicy.offlineUnlockAction(base + "offline/unlock?uid=QA001"), "unlock refuses query data");
        check(!OriginPolicy.offlineUnlockAction(OriginPolicy.STUDENTS_ENTRY + "offline/unlock"), "official page can't request local unlock");
        check("home".equals(OriginPolicy.privateAccountRoute(base + "screen/home")), "private home route");
        check("timetable-7".equals(OriginPolicy.privateAccountRoute(base + "screen/timetable-7")), "exact weekday suffix");
        check(OriginPolicy.privateAccountRoute(base + "screen/timetable-8") == null, "unknown day");
        check(OriginPolicy.privateAccountRoute(base + "screen/home?student=QA001") == null, "no query data on private route");
        check(OriginPolicy.privateAccountRoute(base + "screen/%68ome") == null, "no encoded route names");
        check(OriginPolicy.privateAccountRoute(base + "screen/idcard#secret") == null, "no fragment data");
        check(OriginPolicy.privateAccountRoute(OriginPolicy.UIMS_ENTRY + "screen/home") == null, "portal is not private renderer");
        check("results".equals(OriginPolicy.privateAccountRoute(base + "screen/results")), "exact plural results token");
        check(OriginPolicy.privateAccountRoute(base + "screen/result") == null, "undefined singular route blocked");
        check("subject-42".equals(OriginPolicy.privateAccountRoute(base + "screen/subject-42")), "positive opaque subject ID");
        check(OriginPolicy.privateAccountRoute(base + "screen/subject-042") == null, "non-canonical ID denied");
        check("subject-9223372036854775807".equals(OriginPolicy.privateAccountRoute(base + "screen/subject-9223372036854775807")), "i64 boundary accepted");
        check(OriginPolicy.privateAccountRoute(base + "screen/subject-9223372036854775808") == null, "subject ID overflow denied");
        check("prediction-7".equals(OriginPolicy.privateAccountRoute(base + "screen/prediction-7")), "minimum horizon accepted");
        check("prediction-90".equals(OriginPolicy.privateAccountRoute(base + "screen/prediction-90")), "maximum horizon accepted");
        check(OriginPolicy.privateAccountRoute(base + "screen/prediction-6") == null, "horizon below minimum denied");
        check(OriginPolicy.privateAccountRoute(base + "screen/prediction-91") == null, "horizon above maximum denied");
        check(OriginPolicy.privateAccountRoute(base + "screen/edit-subject-42") == null, "no hidden editor bridge");
        check("sync".equals(OriginPolicy.privateAccountRoute(base + "screen/sync")), "read-only sync information route");
        System.out.println("OfflineUnlockGateTest: " + assertions + " checks passed");
    }
}
