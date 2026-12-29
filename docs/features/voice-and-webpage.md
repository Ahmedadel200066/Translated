# Voice translation and web-page translation

Two modes the owner described on 29 December 2026, written down as features with their
cost, not as promises. Nothing here is built yet.

## Listening (translate what it hears)

A listening switch that takes an audio source, detects speech, transcribes it locally,
translates it and shows it in the subtitle window. Two sources, one switch each:
microphone (his own voice or someone in the room) and system audio (whatever Windows is
playing: video, game, call).

Costs, from measurements already taken for Player:
- Arabic speech model, FastConformer-CTC int8: 174 MB, 9.2% median WER on ten minutes of
  real Egyptian speech (FLEURS ar_eg), first result 0.1 s, real-time factor 0.01 on two
  cores, about 500 MB RAM while listening.
- English speech model, streaming Zipformer int8: 71 MB.
- VAD: a few MB. Translation reuses the offline engine, no extra model.
- Installed size: +245 MB on top of translation, roughly 330 MB for speech plus translation.
- Effort: microphone only, about 3 weeks. Adding WASAPI loopback for system audio is the
  other 1 to 3 weeks and is the fiddly half.

Caveat to put inside the app, not only in the docs: at 9.2% WER the subtitles are useful,
not exact. Names and dialect words will be wrong.

## Web pages

Three readings, cheapest first:
1. Hover and hotkey keep working inside the browser through UI Automation. Costs nothing,
   already in the plan. One word or line at a time, not a whole article.
2. OCR over the visible area, translated text drawn over it. 1 to 2 weeks. Bad for long
   articles: slow and loses layout.
3. A reading pane inside the app: open the URL in its own WebView2, pull the page text from
   the DOM, translate paragraph by paragraph, show it in place or side by side with Arabic
   shaping and right-to-left. 2 to 3 weeks, no extra model size. This is what a user would
   call "translating the page".

Decision: (1) in v1 because it is free. (3) is the first post-v1 feature, priced at 2 to 3
weeks. Skip (2). Note the honest conflict: browsers translate pages for free, so (3) is only
worth building offline with our own engine.
