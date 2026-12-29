# Architecture

Status: decided, not yet built. Every number below is either published (with the source named) or measured in our own test (Player's Arabic ASR run, 28 Dec 2026). Nothing here is a promise until it is measured in this app.

## Scope of the first version

- Hover a word in any Windows app and see the Arabic translation next to the pointer.
- Hotkey to translate whatever is under the pointer.
- Both directions, English to Arabic by default.
- Live translated subtitles over any audio playing in Windows.
- Everything works offline. Online engines are an optional quality upgrade, never a requirement.

## Components

| Layer | Choice | Size | Licence |
|---|---|---|---|
| Translation | CTranslate2 (`ct2rs`) + OPUS-MT int8, both directions | ~80 MB per direction after int8 (308 MB fp32) | Apache-2.0 models, MIT library |
| Speech to text, Arabic | sherpa-onnx, FastConformer-CTC int8 | 174 MB | Apache-2.0 |
| Speech to text, English | sherpa-onnx Streaming Zipformer | 71 MB int8 encoder (293 MB full) | Apache-2.0 |
| Voice activity | Silero VAD through the same bindings | few MB | MIT |
| OCR fallback | Tesseract with `tessdata_best` Arabic | 12.6 MB | Apache-2.0 |
| Text under the cursor | UI Automation first, OCR when the app exposes nothing | none | Windows API |
| Audio capture | WASAPI loopback, 16 kHz mono | none | Windows API |
| Settings window | Tauri 2 (WebView2) | runtime | MIT / Apache-2.0 |
| Translation bubble | native layered window, `WS_EX_TRANSPARENT` + `WS_EX_NOACTIVATE` | none | - |
| Arabic text rendering | `player-text` (cosmic-text + Noto fonts) | fonts ~740 KB | SIL OFL fonts |
| Core | Rust | - | - |

Installed size: roughly 450-500 MB with everything. Peak memory around 800 MB to 1 GB if every model is loaded at once, so models load on demand and unload when idle.

## Why these choices

**Translation: CTranslate2 + OPUS-MT.** Both directions are Apache-2.0, which keeps a future commercial release open. One code path handles both directions, and Rust bindings exist. Mozilla's Bergamot models are smaller and faster (31.5 MB per direction, 16 ms median per sentence, COMET 86.0 on Flores-200) but the engine is C++ with no clean Rust path, and independent scoring puts the two engines close on quality: English to Arabic 9.17 (Bergamot), 8.87 (Argos), 9.42 (Marian) out of 10; Arabic to English 7.22, 7.28, 8.32. Bergamot stays as the option if install size becomes the constraint, cutting roughly 100 MB.

NLLB-200 is excluded: its licence is CC-BY-NC-4.0, which forbids commercial use.

**Speech: sherpa-onnx.** Already measured here for Arabic: 9.2% median WER on ten minutes of real Egyptian speech, 0.1 s to first result, 0.01 real-time factor on two cores, about 500 MB RAM. Small Whisper models land at 42-52% WER on Arabic, which is not usable.

**OCR: Tesseract first.** Windows OCR is free on disk but depends on the Arabic language pack being installed, and we have not confirmed Arabic is available in it. Bundling `tessdata_best` Arabic (12.6 MB) removes that dependency: 84.0% of characters correct against 78.3% for the 1.4 MB fast model, at 1.08 s per page.

**Bubble: native window, not WebView2.** A WebView2 window costs tens of megabytes and the bubble appears and disappears dozens of times a minute. Arabic shaping and bidi come from `player-text`, which already handles mixed Arabic, digits and Latin on one line.

## Before the core is written

1. Measure on Flores-200 devtest (1012 sentences, both directions): COMET, BLEU, first-sentence latency, median latency, memory, for OPUS-MT int8 against Argos and Bergamot on two cores. Acceptance: COMET within 2 points of the best, median under 150 ms, first sentence under 800 ms.
2. Check whether Windows OCR exposes Arabic on the target machine.
3. Check the target CPU for AVX2, which both CTranslate2 and sherpa-onnx use for speed.

## Known risks

- `sherpa-rs` (the Rust binding) is archived. It is pinned, and falling back to direct FFI against the sherpa-onnx C API is a known path.
- Arabic to English offline quality is measurably weaker than English to Arabic.
- No dictionary ships in v1: the only free English-Arabic dictionary data found is GPL-licensed and thin, so single words go through the engine with the surrounding sentence as context.
