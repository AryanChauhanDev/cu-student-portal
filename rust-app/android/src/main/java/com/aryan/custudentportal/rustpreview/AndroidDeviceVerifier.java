package com.aryan.custudentportal.rustpreview;

import android.app.Activity;
import android.app.KeyguardManager;
import android.content.Intent;
import android.hardware.biometrics.BiometricManager;
import android.hardware.biometrics.BiometricPrompt;
import android.os.Build;
import android.os.CancellationSignal;
import java.util.concurrent.atomic.AtomicInteger;

/** OS verifier only. This adapter never receives a credential or biometric. */
final class AndroidDeviceVerifier {
    interface Listener {
        void verified(OfflineUnlockGate.Proof proof);
        void closed();
    }

    // Android activity result request codes use the low 16 bits. Never reuse a
    // code in this process; a dismissed old credential screen is not a new approval.
    private static final AtomicInteger NEXT_CREDENTIAL_REQUEST = new AtomicInteger(AndroidRequestCodes.DEVICE_START);
    private Listener active;
    private CancellationSignal signal;
    private int requestCode = -1;

    boolean start(Activity activity,Listener attempt) {
        return start(activity,attempt,"Unlock offline CU Portal","Confirm your device identity to open saved records");
    }

    boolean start(Activity activity,Listener attempt,String title,String detail) {
        if (active != null || attempt == null || activity.isFinishing() || activity.isDestroyed()) return false;
        KeyguardManager keyguard = activity.getSystemService(KeyguardManager.class);
        if (keyguard == null) return false;
        try {
            if (!keyguard.isDeviceSecure()) return false;
            active = attempt;
            if (Build.VERSION.SDK_INT >= 30) startModern(activity, attempt,title,detail);
            else if (!startCredential(activity, keyguard,title,detail)) {
                clear();
                return false;
            }
            return true;
        } catch (RuntimeException | LinkageError unavailable) {
            cancel();
            return false;
        }
    }

    private void startModern(Activity activity,final Listener attempt,String title,String detail) {
        BiometricPrompt prompt = new BiometricPrompt.Builder(activity)
                .setTitle(title)
                .setSubtitle(detail)
                .setAllowedAuthenticators(BiometricManager.Authenticators.BIOMETRIC_STRONG
                        | BiometricManager.Authenticators.DEVICE_CREDENTIAL)
                .setConfirmationRequired(true)
                .build();
        signal = new CancellationSignal();
        prompt.authenticate(signal, activity.getMainExecutor(), new BiometricPrompt.AuthenticationCallback() {
            @Override public void onAuthenticationSucceeded(BiometricPrompt.AuthenticationResult result) {
                if (active != attempt) return;
                int reported=-1;
                if (result!=null) {
                    try { reported=result.getAuthenticationType(); }
                    catch (RuntimeException | LinkageError ignored) { /* Treat as ordinary. */ }
                }
                finish(OfflineUnlockGate.Proof.fromStrongOrCredentialPrompt(
                        Build.VERSION.SDK_INT,reported,BiometricPrompt.AUTHENTICATION_RESULT_TYPE_BIOMETRIC));
            }
            @Override public void onAuthenticationError(int error, CharSequence ignored) {
                if (active != attempt) return;
                finish(null);
            }
            // An unsuccessful sensor attempt is not authorization; Android
            // controls retries and sends a terminal error or explicit success.
        });
    }

    @SuppressWarnings("deprecation")
    private boolean startCredential(Activity activity,KeyguardManager keyguard,String title,String detail) {
        // API 29: request the system credential activity instead of relying on
        // older BiometricPrompt combinations that don't expose a strong rule.
        Intent intent = keyguard.createConfirmDeviceCredentialIntent(
                title,detail);
        if (intent == null) return false;
        int code = NEXT_CREDENTIAL_REQUEST.getAndIncrement();
        if (code > AndroidRequestCodes.DEVICE_LAST) return false;
        requestCode = code;
        activity.startActivityForResult(intent, requestCode);
        return true;
    }

    boolean receiveCredentialResult(int code, int result) {
        if (active == null || requestCode < 0 || code != requestCode) return false;
        finish(result == Activity.RESULT_OK ? OfflineUnlockGate.Proof.ORDINARY : null);
        return true;
    }

    void cancel() {
        CancellationSignal old = signal;
        clear(); // Ignore any error callback caused by this cancellation.
        if (old != null) old.cancel();
    }

    private void finish(OfflineUnlockGate.Proof proof) {
        Listener listener = active;
        clear();
        if (listener == null) return;
        if (proof!=null) listener.verified(proof);
        else listener.closed();
    }

    private void clear() {
        active = null;
        signal = null;
        requestCode = -1;
    }
}
