package com.aryan.custudentportal.rustpreview;

import android.app.NotificationManager;
import android.content.Context;
import android.content.SharedPreferences;
import android.content.res.AssetFileDescriptor;
import android.media.AudioAttributes;
import android.media.AudioManager;
import android.media.SoundPool;
import android.os.SystemClock;
import android.provider.Settings;
import android.view.accessibility.AccessibilityManager;
import java.io.IOException;

/** Optional low-volume cues for the app's own controls. Never attached to the CUIMS WebView. */
final class UiFeedback {
    private static final String PREFS = "interface_presentation";
    private static final String KEY = "interface_sounds";
    private final Context app;
    private final UiFeedbackPolicy policy = new UiFeedbackPolicy();
    private SoundPool pool;
    private int navId, actionId;
    private boolean navReady, actionReady, foreground;
    private int playing;

    UiFeedback(Context context) { this.app = context.getApplicationContext(); }

    private SharedPreferences prefs() { return app.getSharedPreferences(PREFS, Context.MODE_PRIVATE); }

    boolean enabled() {
        try { return prefs().getBoolean(KEY, false); }
        catch (RuntimeException unavailable) { return false; }
    }

    boolean setEnabled(boolean enabled) {
        try {
            prefs().edit().putBoolean(KEY, enabled).apply();
            if (enabled) prepare();
            else release();
            return enabled() == enabled;
        } catch (RuntimeException unavailable) {
            release();
            return false;
        }
    }

    void resume() {
        foreground = true;
        if (enabled()) prepare();
    }

    void pause() {
        foreground = false;
        release();
    }

    void quiet() {
        if (pool == null || playing == 0) return;
        try { pool.stop(playing); }
        catch (RuntimeException ignored) { /* feedback is never necessary to complete an action */ }
        playing = 0;
    }

    private void prepare() {
        if (!foreground || pool != null) return;
        try {
            AudioAttributes attributes = new AudioAttributes.Builder()
                    .setUsage(AudioAttributes.USAGE_ASSISTANCE_SONIFICATION)
                    .setContentType(AudioAttributes.CONTENT_TYPE_SONIFICATION)
                    .build();
            pool = new SoundPool.Builder().setAudioAttributes(attributes).setMaxStreams(1).build();
            pool.setOnLoadCompleteListener((source, sample, status) -> {
                if (source != pool || status != 0) return;
                if (sample == navId) navReady = true;
                if (sample == actionId) actionReady = true;
            });
            try (AssetFileDescriptor nav = app.getAssets().openFd("ui_click_nav.wav");
                 AssetFileDescriptor action = app.getAssets().openFd("ui_click_action.wav")) {
                navId = pool.load(nav, 1);
                actionId = pool.load(action, 1);
                if (navId == 0 || actionId == 0) release();
            }
        } catch (IOException | RuntimeException unavailable) {
            release();
        }
    }

    void play(boolean action) {
        if (pool == null || (action ? !actionReady : !navReady)) return;
        try {
            AudioManager audio = app.getSystemService(AudioManager.class);
            NotificationManager notifications = app.getSystemService(NotificationManager.class);
            AccessibilityManager accessibility = app.getSystemService(AccessibilityManager.class);
            if (audio == null || notifications == null || accessibility == null
                    || !UiFeedbackPolicy.allowed(enabled(), foreground,
                    Settings.System.getInt(app.getContentResolver(), Settings.System.SOUND_EFFECTS_ENABLED, 0) == 1,
                    audio.getRingerMode() == AudioManager.RINGER_MODE_NORMAL,
                    notifications.getCurrentInterruptionFilter() == NotificationManager.INTERRUPTION_FILTER_ALL,
                    !audio.isStreamMute(AudioManager.STREAM_SYSTEM) && audio.getStreamVolume(AudioManager.STREAM_SYSTEM) > 0,
                    accessibility.isTouchExplorationEnabled(), audio.getMode() == AudioManager.MODE_NORMAL)) return;
            long now = SystemClock.elapsedRealtime();
            if (!policy.spaced(now)) return;
            playing = pool.play(action ? actionId : navId, .68f, .68f, 1, 0, 1f);
            if (playing != 0) policy.played(now);
        } catch (RuntimeException ignored) { /* no fallback to a different stream or default sound */ }
    }

    private void release() {
        SoundPool previous = pool;
        pool = null;
        navReady = actionReady = false;
        navId = actionId = playing = 0;
        policy.reset();
        if (previous != null) {
            try {
                previous.setOnLoadCompleteListener(null);
                previous.release();
            } catch (RuntimeException ignored) { /* feature degrades silently */ }
        }
    }
}
