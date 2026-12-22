package com.aryan.custudentportal.rustpreview;

import android.content.Context;
import android.hardware.biometrics.BiometricManager;
import android.os.Build;
import java.util.ArrayList;

/** A capability check can show a preference; only an OS result can prove strong authentication. */
enum PrivacyMenuChoice {
    ENROLL("Set app PIN",NativePinPrompt.Operation.ENROLL),
    CHANGE("Change app PIN",NativePinPrompt.Operation.CHANGE),
    DISARM(NativePinPrompt.Operation.DISARM),
    STRONG_ON(NativePinPrompt.Operation.BIOMETRIC_ON),
    STRONG_OFF(NativePinPrompt.Operation.BIOMETRIC_OFF),
    SIGN_OUT("Review sign-out"),
    RESET("Review preview account reset");

    final String label;
    final NativePinPrompt.Operation operation;

    PrivacyMenuChoice(NativePinPrompt.Operation operation) {
        this(operation.title,operation);
    }

    PrivacyMenuChoice(String label) {
        this(label,null);
    }

    PrivacyMenuChoice(String label,NativePinPrompt.Operation operation) {
        this.operation=operation;
        this.label=label;
    }

    static boolean canOfferStrong(Context context) {
        if (Build.VERSION.SDK_INT<30) return false;
        try {
            final BiometricManager service=context.getSystemService(BiometricManager.class);
            return service!=null && service.canAuthenticate(BiometricManager.Authenticators.BIOMETRIC_STRONG)
                    ==BiometricManager.BIOMETRIC_SUCCESS;
        } catch (RuntimeException | LinkageError unavailable) {
            return false;
        }
    }

    static PrivacyMenuChoice[] available(Context context) {
        final ArrayList<PrivacyMenuChoice> items=new ArrayList<>();
        items.add(ENROLL);items.add(CHANGE);items.add(DISARM);
        if (Build.VERSION.SDK_INT>=30) {
            if (canOfferStrong(context)) items.add(STRONG_ON);
            // Always permit disarming a previous opt-in if enrollment or hardware changes.
            items.add(STRONG_OFF);
        }
        items.add(SIGN_OUT);items.add(RESET);
        return items.toArray(new PrivacyMenuChoice[0]);
    }
}
