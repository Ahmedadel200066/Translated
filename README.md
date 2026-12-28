# Translated

An instant translator for Windows: rest the pointer on any text, or press a hotkey, and the Arabic translation appears right next to it. Arabic ⇄ English.

> **Status: design and research stage.** There is no code in this repository yet. The feature list, market research and open decisions are settled first; the core lands after that.

## What it is meant to be

A replacement for the old paid hover-translator programs (Babylon, Ace Translator, Cursor Translator era) built for Arabic first instead of English first:

- **Hover to translate** in any app: browsers, PDFs, menus, chat, games (with an OCR fallback where the app does not expose its text).
- **Hotkey** to translate whatever is under the pointer on demand.
- **Word, line, sentence or paragraph**, chosen by the user.
- **Pronunciation** of the word, and a word history.
- Later: an **overlay that follows any audio playing in Windows** and shows translated subtitles.

## Not decided yet

- Final product name (Translated is a working name).
- Default direction (Arabic to English or the reverse).
- Translation provider and who pays for it.
- Whether the audio overlay ships in the first version.

## Requirements (expected)

- Windows 10 build 19041 or later, or Windows 11.
- Arabic OCR support installed for the Windows OCR path (the app will check and guide this).

## License

Not chosen yet.
