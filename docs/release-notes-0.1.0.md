# Translated 0.1.0, first test build (Windows x64)

Plain, deliberately unstyled window. This build exists so the interface can be tried before any
design work. It is not the finished product.

**What works:** a Translate button and the global hotkey Ctrl+Alt+T both take the clipboard text,
translate it offline with Mozilla's Bergamot models running on a pure-Rust engine, and show the
translation in a small frameless bubble next to the pointer that closes itself after six seconds.
A light/dark switch repaints the window. English to Arabic is the default; Arabic text is detected
and translated the other way.

**What does not exist yet:** reading the text under the pointer, OCR, speech, tray icon, model
download inside the app, settings that persist.

**Models are not inside the executable.** They are 72.6 MB, so `fetch-models.sh` downloads them into
`models/enar` and `models/aren` next to the program. Without them the window opens and says the
models are missing; it does not translate.

**This build has never been run on Windows.** It was cross-compiled on Linux, and the machine that
built it has no Windows and no Wine. The engine, the model files and the core are tested; the
window, the hotkey and the bubble are compiled but unrun. First launch is the real test.

**Quality:** these are Mozilla's current Firefox models (v2.2, 31.5 MB per direction) on a
pure-Rust port of Mozilla's own engine, measured on the first 40 sentences of Flores-200 devtest:
English to Arabic 27.8 BLEU / 60.3 chrF, Arabic to English 36.1 / 64.5. Mozilla's C++ engine on the
same sentences and the same model files scores 27.6 / 61.3 and 36.4 / 64.9, so the port matches the
reference engine within 0.35 BLEU.

The fast int8 kernel is compiled into the Windows binary (it was silently falling back to a scalar path in earlier builds). Expected speed is about 70-90 ms per sentence. That figure was measured on Linux with the same kernel; it has not been measured on Windows.

An older, larger pair (v2.1, 43 MB per direction, 95 MB in total) scores slightly higher on the
same sentences: 28.6 en-ar and 38.2 ar-en. It is two URL changes in fetch-models.sh if quality
matters more than the download size.
