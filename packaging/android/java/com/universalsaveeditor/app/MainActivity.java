package com.universalsaveeditor.app;

import android.app.NativeActivity;
import android.content.Context;
import android.graphics.Rect;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.os.Process;
import android.text.InputType;
import android.view.KeyEvent;
import android.view.View;
import android.view.ViewGroup;
import android.view.WindowInsets;
import android.view.inputmethod.BaseInputConnection;
import android.view.inputmethod.EditorInfo;
import android.view.inputmethod.InputConnection;
import android.view.inputmethod.InputMethodManager;

/**
 * NativeActivity has no text-input connection, so on-screen keyboards can't type into it.
 * This adds an invisible view that receives the keyboard's text and hands it to the Rust app
 * (libuniversal_save_editor.so, loaded below).
 */
public class MainActivity extends NativeActivity {
    static {
        System.loadLibrary("universal_save_editor");
    }

    /** Typed text. */
    static native void nativeText(String text);

    /** A key without text (Android key code): backspace, enter, arrows. */
    static native void nativeKey(int keyCode);

    /** Bottom edge of the area not covered by the keyboard or system bars (window pixels). */
    static native void nativeInset(int bottom);

    /** The activity that owns the native side; there is one per process. */
    private static MainActivity live;
    /** Android started a second copy, which the native side closes at once. */
    private boolean duplicate;

    private KeyboardView keyboardView;
    private final Handler handler = new Handler(Looper.getMainLooper());
    private int lastBottom = -1;
    private int settleTicks = 0;

    private final Runnable settle = new Runnable() {
        @Override
        public void run() {
            pushInset();
            if (--settleTicks > 0) {
                handler.postDelayed(this, 100);
            }
        }
    };

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        duplicate = live != null;
        if (!duplicate) {
            live = this;
        }
        super.onCreate(savedInstanceState);
        keyboardView = new KeyboardView(this);
        addContentView(keyboardView, new ViewGroup.LayoutParams(1, 1));
        getWindow().getDecorView().setOnApplyWindowInsetsListener(new View.OnApplyWindowInsetsListener() {
            @Override
            public WindowInsets onApplyWindowInsets(View v, WindowInsets insets) {
                trackInset();
                return v.onApplyWindowInsets(insets);
            }
        });
    }

    /**
     * The native event loop runs once per process and doesn't stop when the activity goes, so
     * NativeActivity would wait for it until Android reports the app as not responding. End the
     * process instead; the next start gets a fresh one.
     */
    @Override
    protected void onDestroy() {
        if (duplicate) {
            super.onDestroy();
            return;
        }
        live = null;
        Process.killProcess(Process.myPid());
    }

    @Override
    public void onGlobalLayout() {
        super.onGlobalLayout();
        trackInset();
    }

    /**
     * Sends the visible area to Rust (which repaints when it changes) and keeps checking for a
     * second, in case the last layout callback after the keyboard moves is missed.
     */
    private void trackInset() {
        pushInset();
        settleTicks = 10;
        handler.removeCallbacks(settle);
        handler.postDelayed(settle, 100);
    }

    private void pushInset() {
        View decor = getWindow().getDecorView();
        Rect r = new Rect();
        decor.getWindowVisibleDisplayFrame(r);
        int[] top = new int[2];
        decor.getLocationOnScreen(top);
        // In window coordinates, like the content rect NativeActivity reports.
        int bottom = r.bottom - top[1];
        if (bottom != lastBottom) {
            lastBottom = bottom;
            nativeInset(bottom);
        }
    }

    /** Called from Rust when a text field gains or loses focus. */
    public void setKeyboard(final boolean show) {
        runOnUiThread(new Runnable() {
            @Override
            public void run() {
                InputMethodManager imm = (InputMethodManager) getSystemService(Context.INPUT_METHOD_SERVICE);
                if (show) {
                    keyboardView.requestFocus();
                    imm.restartInput(keyboardView);
                    imm.showSoftInput(keyboardView, 0);
                } else {
                    imm.hideSoftInputFromWindow(keyboardView.getWindowToken(), 0);
                }
                trackInset();
            }
        });
    }

    static class KeyboardView extends View {
        KeyboardView(Context c) {
            super(c);
            setFocusable(true);
            setFocusableInTouchMode(true);
        }

        @Override
        public boolean onCheckIsTextEditor() {
            return true;
        }

        @Override
        public InputConnection onCreateInputConnection(EditorInfo out) {
            // Plain characters, no suggestions or auto-correct: game names and numbers.
            out.inputType = InputType.TYPE_CLASS_TEXT | InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
                    | InputType.TYPE_TEXT_FLAG_NO_SUGGESTIONS;
            out.imeOptions = EditorInfo.IME_FLAG_NO_EXTRACT_UI | EditorInfo.IME_FLAG_NO_FULLSCREEN | EditorInfo.IME_ACTION_DONE;
            return new Connection(this);
        }
    }

    /** Forwards everything the keyboard does; the app's own text field holds the text. */
    static class Connection extends BaseInputConnection {
        /** Length of the word being composed, already sent to the app. */
        private int composing = 0;

        Connection(View v) {
            super(v, false);
        }

        private void replaceComposing(CharSequence text) {
            for (int i = 0; i < composing; i++) {
                nativeKey(KeyEvent.KEYCODE_DEL);
            }
            composing = 0;
            if (text != null && text.length() > 0) {
                nativeText(text.toString());
            }
        }

        @Override
        public boolean commitText(CharSequence text, int newCursorPosition) {
            replaceComposing(text);
            return true;
        }

        @Override
        public boolean setComposingText(CharSequence text, int newCursorPosition) {
            replaceComposing(text);
            composing = text == null ? 0 : text.length();
            return true;
        }

        @Override
        public boolean finishComposingText() {
            composing = 0;
            return true;
        }

        @Override
        public boolean deleteSurroundingText(int before, int after) {
            for (int i = 0; i < before; i++) {
                nativeKey(KeyEvent.KEYCODE_DEL);
            }
            for (int i = 0; i < after; i++) {
                nativeKey(KeyEvent.KEYCODE_FORWARD_DEL);
            }
            return true;
        }

        @Override
        public boolean sendKeyEvent(KeyEvent e) {
            if (e.getAction() == KeyEvent.ACTION_DOWN) {
                int ch = e.getUnicodeChar();
                if (ch != 0 && !Character.isISOControl(ch)) {
                    nativeText(String.valueOf((char) ch));
                } else {
                    nativeKey(e.getKeyCode());
                }
            }
            return true;
        }

        @Override
        public boolean performEditorAction(int action) {
            nativeKey(KeyEvent.KEYCODE_ENTER);
            return true;
        }
    }
}
