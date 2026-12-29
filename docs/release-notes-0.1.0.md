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

**Models are not inside the executable.** They are 94 MB, so `fetch-models.sh` downloads them into
`models/enar` and `models/aren` next to the program. Without them the window opens and says the
models are missing; it does not translate.

**This build has never been run on Windows.** It was cross-compiled on Linux, and the machine that
built it has no Windows and no Wine. The engine, the model files and the core are tested; the
window, the hotkey and the bubble are compiled but unrun. First launch is the real test.

**Quality:** the same Bergamot model the C++ Firefox engine uses. Measured on Flores-200 devtest
against that C++ engine on the same sentences: English to Arabic 28.6 BLEU against 28.0, Arabic to
English 38.2 against 39.2. About 70-87 ms per sentence on two cores.

The fast int8 kernel is compiled into the Windows binary (it was silently falling back to a scalar path in earlier builds). Expected speed is about 70-90 ms per sentence. That figure was measured on Linux with the same kernel; it has not been measured on Windows.

## If the window does not work, test the engine on its own

`translated-cli.exe --models models "The quick brown fox jumps over the lazy dog."` prints the
translation and nothing else. It is the same engine and the same models as the window, so if it
prints Arabic and the window does not, the problem is the interface, not the translation.
