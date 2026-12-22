package com.aryan.custudentportal.rustpreview;

import android.animation.ValueAnimator;
import android.content.Context;
import android.content.res.ColorStateList;
import android.content.res.Configuration;
import android.graphics.Color;
import android.graphics.Typeface;
import android.graphics.drawable.Drawable;
import android.graphics.drawable.GradientDrawable;
import android.graphics.drawable.RippleDrawable;
import android.graphics.drawable.StateListDrawable;
import android.util.TypedValue;
import android.view.Gravity;
import android.widget.Button;
import android.widget.EditText;
import android.widget.LinearLayout;
import android.widget.TextView;

/** Presentation helpers for the small native controls around the Rust screens. */
final class UiChrome {
    static int dp(Context c, int dp) {
        return Math.round(dp * c.getResources().getDisplayMetrics().density);
    }

    static boolean deviceDark(Context c) {
        return (c.getResources().getConfiguration().uiMode & Configuration.UI_MODE_NIGHT_MASK)
                == Configuration.UI_MODE_NIGHT_YES;
    }

    static boolean dialogDark(Context c) {
        TypedValue value = new TypedValue();
        if (c.getTheme().resolveAttribute(android.R.attr.colorBackground, value, true)
                && value.type >= TypedValue.TYPE_FIRST_COLOR_INT && value.type <= TypedValue.TYPE_LAST_COLOR_INT) {
            return .2126 * Color.red(value.data) + .7152 * Color.green(value.data) + .0722 * Color.blue(value.data) < 128;
        }
        return deviceDark(c);
    }

    static int surface(boolean dark) { return dark ? 0xff151315 : 0xfffffaf1; }

    static int foreground(boolean dark) { return dark ? 0xfff8f5f6 : 0xff28211c; }

    static int muted(boolean dark) { return dark ? 0xffc1b5bd : 0xff62564d; }

    static void text(TextView text, boolean dark, boolean headline) {
        text.setTextColor(headline ? foreground(dark) : muted(dark));
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, headline ? 16 : 14);
        text.setLineSpacing(dp(text.getContext(), 2), 1f);
        if (headline) {
            text.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
            text.setAccessibilityHeading(true);
        }
    }

    static TextView fieldLabel(Context c, boolean dark, String label) {
        TextView text=new TextView(c);
        text.setText(label);
        text.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        text.setTextColor(foreground(dark));
        text.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        text.setPadding(0,dp(c,12),0,dp(c,5));
        return text;
    }

    static LinearLayout scopeNote(Context c, boolean dark, String label, String explanation) {
        LinearLayout note=new LinearLayout(c);
        note.setOrientation(LinearLayout.VERTICAL);
        note.setPadding(dp(c,12),dp(c,8),dp(c,12),dp(c,9));
        note.setBackground(shape(c, surface(dark), dark ? 0xff3d363c : 0xffd7cbbc, 1));
        TextView eyebrow=new TextView(c);
        eyebrow.setText(label);
        eyebrow.setTextColor(dark ? 0xffffa5b5 : 0xff9c1833);
        eyebrow.setTextSize(TypedValue.COMPLEX_UNIT_SP, 12);
        eyebrow.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));
        eyebrow.setLetterSpacing(.045f);
        note.addView(eyebrow);
        TextView body=new TextView(c);
        body.setText(explanation);
        text(body,dark,false);
        body.setPadding(0,dp(c,2),0,0);
        note.addView(body);
        return note;
    }

    static void input(EditText field, boolean dark) {
        Context c = field.getContext();
        int border = dark ? 0xff51474e : 0xffa79584;
        int focus = dark ? 0xffff9eb1 : 0xff92243a;
        StateListDrawable background=new StateListDrawable();
        background.addState(new int[]{android.R.attr.state_focused}, shape(c,surface(dark),focus,2));
        background.addState(new int[]{}, shape(c,surface(dark),border,1));
        field.setBackground(background);
        field.setTextColor(foreground(dark));
        field.setHintTextColor(muted(dark));
        field.setMinHeight(dp(c,48));
        field.setPadding(dp(c,12),dp(c,9),dp(c,12),dp(c,9));
    }

    static void button(Button button, boolean dark, boolean primary) {
        Context c = button.getContext();
        button.setAllCaps(false);
        button.setMinimumWidth(0);
        button.setMinWidth(0);
        button.setMinimumHeight(dp(c, 48));
        button.setMinHeight(dp(c, 48));
        button.setGravity(Gravity.CENTER);
        button.setPadding(dp(c, 8), dp(c, 6), dp(c, 8), dp(c, 6));
        button.setTextSize(TypedValue.COMPLEX_UNIT_SP, 14);
        button.setTypeface(Typeface.create("sans-serif-medium", Typeface.NORMAL));

        int fill = primary ? 0xffa51f3a : surface(dark);
        int text = primary ? Color.WHITE : foreground(dark);
        int border = primary ? 0xffb94860 : dark ? 0xff51474e : 0xffa79584;
        int focused = dark ? 0xffff9eb1 : 0xff92243a;
        int pressed = primary ? 0xff87142c : dark ? 0xff34252d : 0xffeee3d6;
        int[][] textStates = {{-android.R.attr.state_enabled}, {}};
        button.setTextColor(new ColorStateList(textStates, new int[]{muted(dark), text}));
        StateListDrawable states = new StateListDrawable();
        states.addState(new int[]{-android.R.attr.state_enabled},
                shape(c, surface(dark), dark ? 0xff3b323a : 0xffd7cbbc, 1));
        states.addState(new int[]{android.R.attr.state_focused}, shape(c, fill, focused, 2));
        states.addState(new int[]{android.R.attr.state_pressed}, shape(c, pressed, border, 1));
        states.addState(new int[]{android.R.attr.state_selected}, shape(c, fill, focused, 2));
        states.addState(new int[]{}, shape(c, fill, border, 1));
        Drawable background = states;
        if (ValueAnimator.areAnimatorsEnabled()) {
            background = new RippleDrawable(ColorStateList.valueOf(dark || primary ? 0x30ffffff : 0x20901831),
                    states, shape(c, Color.WHITE, Color.TRANSPARENT, 0));
        }
        button.setStateListAnimator(null);
        button.setBackground(background);
    }

    static LinearLayout.LayoutParams actionSlot(LinearLayout group) {
        Context c = group.getContext();
        LinearLayout.LayoutParams lp = new LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1);
        lp.setMarginStart(dp(c, 3));
        lp.setMarginEnd(dp(c, 3));
        return lp;
    }

    private static GradientDrawable shape(Context c, int fill, int line, int strokeDp) {
        GradientDrawable d = new GradientDrawable();
        d.setColor(fill);
        d.setCornerRadius(dp(c, 11));
        if (strokeDp != 0) d.setStroke(dp(c, strokeDp), line);
        return d;
    }

    private UiChrome() {}
}
