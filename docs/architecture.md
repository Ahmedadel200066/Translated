# Architecture

Status: engine choice measured, core and a plain Windows test build in place, no model wired in yet. Every number below is either published (with the source named) or measured in our own test (Player's Arabic ASR run, 28 Dec 2026). Nothing here is a promise until it is measured in this app.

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


## Measured 29 December 2026: which engine actually wins

Flores-200 devtest, 1012 sentences per direction, two cores pinned, single-sentence calls
(the way the app uses it). COMET could not be run on the build machine: the 2.3 GB fp32
checkpoint does not fit in its 1.9 GB of RAM, and the smaller checkpoint's download host is
dead. So the table is BLEU and chrF, on the same 250 sentences for all three engines.

| Engine | en-ar BLEU / chrF | ar-en BLEU / chrF | median ms | first sentence | peak RAM | disk per direction |
|---|---|---|---|---|---|---|
| Bergamot (Mozilla intgemm) | 29.29 / 61.24 | 38.33 / 64.82 | 22 | 0.34 s | 626-700 MB | 43 MB |
| OPUS-MT int8 (CTranslate2) | 20.86 / 54.05 | 31.87 / 59.54 | 181-191 | 1.34 s | 473-618 MB | 77 MB |
| Argos 1.11.0 | 14.82 / 41.71 | 27.40 / 56.29 | 260-277 | 0.88-1.45 s | 609-697 MB | 92 MB |

On the full 1012 sentences Bergamot and OPUS-MT barely move (en-ar 29.27 / 20.44, ar-en
39.25 / 32.10). Bergamot's own published figures for the same models are 29.4 and 38.9, which
matches, so the harness is measuring the right thing.

Consequences:
- Bergamot wins on quality, speed and size at once. The original argument for OPUS-MT was that
  CTranslate2 has a Rust binding, and that argument no longer holds the decision on its own.
- OPUS-MT int8 fails both halves of the acceptance line: 8 BLEU behind on en-ar, and 190 ms
  average against a 150 ms limit.
- Argos is last on quality and slowest. Out.

## Where the engine decision stands

The plan was to convert Bergamot's fp32 student models to CTranslate2 int8 and keep one Rust
path. That is not possible as written: Mozilla publishes the Arabic models only as intgemm
8-bit binaries, and the public Bergamot model server has 33 models with no Arabic pair at all.
There is no fp32 checkpoint to convert.

Both of those routes are now moot. The crate `fxtranslate` is a Rust reimplementation of the
Firefox Translations inference engine: it reads `*.intgemm.alphas.bin` directly, brings its own
SentencePiece tokeniser, lexical shortlist reader and greedy decoder, and needs no C++ at all.
So the Bergamot weights run on a pure-Rust runtime, which is the only thing that makes a Windows
build we can produce ourselves possible.

Measured against the C++ engine on the same 40 Flores sentences, which isolates the port rather
than the model:

| Direction | Rust port | C++ engine |
|---|---|---|
| English to Arabic | 28.6 BLEU / 61.27 chrF | 27.97 / 60.89 |
| Arabic to English | 38.17 / 66.54 | 39.15 / 66.70 |

Speed on two cores with the crate's `fast` feature: 86 ms to load, first sentence 140 ms including
that load, median 70-81 ms, mean 82-87 ms, p90 156-168 ms per sentence. Without `fast` the int8
GEMM is a scalar stub and it drops to about 800 ms, so the feature is required, not optional.

For the record, the dequantise route was implemented before it was abandoned: the marian binary
format was parsed and all 54 intgemm tensors plus the embedding were dequantised into a 170 MB
fp32 model, but the C++ engine segfaults loading it (inside `EncoderTransformer::build`). It is
not needed any more.

Separately: the Windows CTranslate2 build on PyPI is MSVC-mangled and exports no C API, so a
mingw-linked Rust binary cannot call it. Nothing in this project depends on it now.

## The Windows test build

`apps/translated-win` is a deliberately plain Win32 window: a Translate button, a light/dark
switch, a global hotkey (Ctrl+Alt+T), clipboard input and a frameless Arabic bubble that closes
itself. It exists so the interaction can be felt before any design work. Its engine is a
placeholder that echoes the text, so nothing in it is a translation yet. It builds to a 1.3 MB
PE32+ executable from Linux (see docs/build-windows.md) and has never been run on Windows.
