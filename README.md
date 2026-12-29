# Translated

An instant translator for Windows: rest the pointer on any text, or press a hotkey, and the Arabic translation appears right next to it. Both directions, English to Arabic by default. Works offline.

> **Status: architecture decided, no code yet.** The scope, the models and the sizes are settled in [docs/architecture.md](docs/architecture.md). The core starts after one measurement pass on translation quality.

## What it does

- **Hover to translate** in any app: browsers, PDFs, menus, chat, and games through an OCR fallback.
- **Hotkey** to translate whatever is under the pointer.
- **Word, line, sentence or paragraph**, chosen by the user.
- **Live translated subtitles** over any audio playing in Windows.
- **Offline by default.** Online engines are an optional quality upgrade, not a requirement.
- The subtitle and translation windows start off and are enabled from inside the app.

## Size and requirements

Roughly 450-500 MB installed, because the models ship with the app: 80 MB per translation direction, 174 MB for Arabic speech, 71 MB for English speech, 12.6 MB for Arabic OCR.

- Windows 10 build 19041 or later, or Windows 11.
- An x64 CPU with AVX2 for the fastest speech and translation paths.
- Internet once, to download the app. After that it runs offline.

## Licence

Not chosen yet.
