package com.aryan.custudentportal.rustpreview;

public final class UiFeedbackPolicyTest {
    private static int checked;
    private static void expect(boolean condition, String label) {
        if (!condition) throw new AssertionError(label);
        checked++;
    }
    public static void main(String[] args) {
        expect(UiFeedbackPolicy.localActivation(true,true,true,true,false), "direct owned local gesture");
        expect(!UiFeedbackPolicy.localActivation(false,true,true,true,false), "reject another or official WebView");
        expect(!UiFeedbackPolicy.localActivation(true,false,true,true,false), "reject subframe");
        expect(!UiFeedbackPolicy.localActivation(true,true,false,true,false), "reject non-GET");
        expect(!UiFeedbackPolicy.localActivation(true,true,true,false,false), "reject programmatic navigation");
        expect(!UiFeedbackPolicy.localActivation(true,true,true,true,true), "reject redirects");
        expect(UiFeedbackPolicy.allowed(true,true,true,true,true,true,false,true), "opted in and permitted");
        expect(!UiFeedbackPolicy.allowed(false,true,true,true,true,true,false,true), "off by default");
        expect(!UiFeedbackPolicy.allowed(true,false,true,true,true,true,false,true), "background is silent");
        expect(!UiFeedbackPolicy.allowed(true,true,false,true,true,true,false,true), "system sound off");
        expect(!UiFeedbackPolicy.allowed(true,true,true,false,true,true,false,true), "silent/vibrate ringer");
        expect(!UiFeedbackPolicy.allowed(true,true,true,true,false,true,false,true), "Do Not Disturb");
        expect(!UiFeedbackPolicy.allowed(true,true,true,true,true,false,false,true), "muted audio stream");
        expect(!UiFeedbackPolicy.allowed(true,true,true,true,true,true,true,true), "no competing TalkBack sounds");
        expect(!UiFeedbackPolicy.allowed(true,true,true,true,true,true,false,false), "in-call/abnormal audio mode");
        UiFeedbackPolicy gap=new UiFeedbackPolicy();
        expect(!gap.spaced(-1), "invalid clock");
        expect(gap.spaced(0), "first action can play");
        gap.played(100);
        expect(!gap.spaced(100), "no duplicate at same tick");
        expect(!gap.spaced(189), "minimum interval");
        expect(gap.spaced(190), "next deliberate action can play");
        expect(!gap.spaced(99), "do not play on clock rollback");
        gap.reset();
        expect(gap.spaced(100), "fresh foreground generation");
        System.out.println("UI feedback policy: "+checked+" checks passed.");
    }
}
