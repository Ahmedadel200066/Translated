package com.ahmedadel.translated;

import android.app.Activity;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Context;
import android.content.Intent;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.widget.Button;
import android.widget.EditText;
import android.widget.TextView;
import android.widget.Toast;

import java.io.File;
import java.io.FileOutputStream;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;

/**
 * The whole Android interface.
 *
 * Android's own text widgets do the Arabic rendering, right-to-left layout and keyboard, so this
 * class only moves text in and out and hands the translation to Rust through JNI.
 *
 * Text comes in three ways, because a phone has no pointer to hover: typed into the box, shared
 * from another app (ACTION_SEND), or selected and translated from the selection menu
 * (ACTION_PROCESS_TEXT). The last one is the closest thing Android has to hovering a word.
 */
public class MainActivity extends Activity {

    static {
        System.loadLibrary("translated_jni");
    }

    /** Loads the models once. Returns false when the model files are missing. */
    private static native boolean nativeInit(String modelsDir);

    /** Translates, detecting the direction from the text. Returns "" on failure. */
    private static native String nativeTranslate(String text);

    /** Translates with a fixed direction: 0 auto, 1 English to Arabic, 2 Arabic to English. */
    private static native String nativeTranslateMode(String text, int mode);

    private final ExecutorService worker = Executors.newSingleThreadExecutor();
    private final Handler ui = new Handler(Looper.getMainLooper());

    private EditText input;
    private TextView result;
    private boolean modelsReady = false;
    /** 0 = detect, 1 = English to Arabic, 2 = Arabic to English. */
    private int directionMode = 0;

    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        setContentView(R.layout.activity_main);

        input = findViewById(R.id.input);
        result = findViewById(R.id.result);
        Button translate = findViewById(R.id.translate);
        Button swap = findViewById(R.id.swap);
        Button copy = findViewById(R.id.copy);

        result.setText(R.string.loading);

        translate.setOnClickListener(v -> translateNow());
        swap.setOnClickListener(v -> {
            directionMode = (directionMode + 1) % 3;
            String label = directionMode == 1 ? "English → Arabic"
                    : directionMode == 2 ? "Arabic → English"
                    : "Direction detected from the text";
            Toast.makeText(this, label, Toast.LENGTH_SHORT).show();
        });
        copy.setOnClickListener(v -> {
            ClipboardManager clipboard = (ClipboardManager) getSystemService(Context.CLIPBOARD_SERVICE);
            clipboard.setPrimaryClip(ClipData.newPlainText("translation", result.getText()));
            Toast.makeText(this, "Copied", Toast.LENGTH_SHORT).show();
        });

        // Models live in the APK's assets and are copied once into the app's private storage,
        // because the engine reads them as files.
        worker.execute(() -> {
            File modelsDir = new File(getFilesDir(), "models");
            boolean ready = false;
            try {
                if (!new File(modelsDir, "enar").exists() || !new File(modelsDir, "aren").exists()) {
                    copyAssetDir("models", modelsDir);
                }
                ready = nativeInit(modelsDir.getAbsolutePath());
            } catch (IOException e) {
                ready = false;
            }
            final boolean ok = ready;
            ui.post(() -> {
                modelsReady = ok;
                result.setText(ok ? "" : getString(R.string.models_missing));
                handleIncomingText(getIntent());
            });
        });
    }

    @Override
    protected void onNewIntent(Intent intent) {
        super.onNewIntent(intent);
        setIntent(intent);
        if (modelsReady) {
            handleIncomingText(intent);
        }
    }

    /** Picks up text shared into the app, or sent by the selection menu. */
    private void handleIncomingText(Intent intent) {
        if (intent == null) {
            return;
        }
        CharSequence text = null;
        String action = intent.getAction();
        if (Intent.ACTION_SEND.equals(action)) {
            text = intent.getCharSequenceExtra(Intent.EXTRA_TEXT);
        } else if (Intent.ACTION_PROCESS_TEXT.equals(action)) {
            text = intent.getCharSequenceExtra(Intent.EXTRA_PROCESS_TEXT);
        }
        if (text != null && text.length() > 0) {
            input.setText(text);
            translateNow();
        }
    }

    private void translateNow() {
        if (!modelsReady) {
            result.setText(R.string.models_missing);
            return;
        }
        final String text = input.getText().toString().trim();
        if (text.isEmpty()) {
            return;
        }
        result.setText("");
        final int mode = directionMode;
        worker.execute(() -> {
            String translated = mode == 0 ? nativeTranslate(text) : nativeTranslateMode(text, mode);
            ui.post(() -> result.setText(translated));
        });
    }

    private void copyAssetDir(String assetPath, File target) throws IOException {
        String[] children = getAssets().list(assetPath);
        if (children == null || children.length == 0) {
            // A file, not a directory.
            if (!target.getParentFile().exists() && !target.getParentFile().mkdirs()) {
                throw new IOException("cannot create " + target.getParentFile());
            }
            try (InputStream in = getAssets().open(assetPath);
                 OutputStream out = new FileOutputStream(target)) {
                byte[] buffer = new byte[1 << 16];
                int read;
                while ((read = in.read(buffer)) > 0) {
                    out.write(buffer, 0, read);
                }
            }
            return;
        }
        if (!target.exists() && !target.mkdirs()) {
            throw new IOException("cannot create " + target);
        }
        for (String child : children) {
            copyAssetDir(assetPath + "/" + child, new File(target, child));
        }
    }

    @Override
    protected void onDestroy() {
        super.onDestroy();
        worker.shutdownNow();
    }
}
