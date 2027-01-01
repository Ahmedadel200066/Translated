# Android

Status: builds to an installable APK for arm64 phones. Never run on a device, because the build
machine has no phone and no emulator.

## Why it is a thin shell around the same engine

The translation core is pure Rust, so it runs on Android unchanged. What Android needs is a way in
and a way out, and both are better done by Android than by us:

- **Text in.** A phone has no pointer to hover, so there are three doors: the text box, the share
  sheet (`ACTION_SEND`), and the selection menu (`ACTION_PROCESS_TEXT`). The last one is the closest
  thing to hovering a word: select text in any app, tap Translate, and the result opens.
- **Text out.** Android's own `TextView` renders Arabic, shapes it, and handles right-to-left
  without us drawing a glyph. That is the one thing we would have had to rebuild from scratch on
  the desktop.
- **The bridge.** `crates/translated-jni` exposes two functions: `nativeInit(modelsDir)` loads the
  Bergamot models once, `nativeTranslate(text)` and `nativeTranslateMode(text, mode)` translate.

## Models

The two models (72.6 MB) ship inside the APK as assets, because offline means offline on first
launch. On the first run the app copies them from the APK into its private storage, because the
engine reads them as files; that copy is a few seconds once.

## Speed, and why this build is the slow one

`fxtranslate`'s accelerated aarch64 GEMM is compiled with `-march=armv8.4-a+i8mm`, and i8mm is an
optional ARMv8.6 feature. Most mid-range phones and anything before 2021 do not have it, and the
result would be an illegal-instruction crash on the first translation. So the Android build asks
for the scalar kernel on purpose (`crates/translated-jni/Cargo.toml`). It runs everywhere and is
several times slower. Once the target phone is known, flipping that one line to
`features = ["fast"]` gives the fast path.

## Building

Locally, with the SDK, NDK 27.0.12077973 and JDK 17:

```sh
export CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang
export CC_aarch64_linux_android=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang
export CXX_aarch64_linux_android=$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin/aarch64-linux-android26-clang++
cargo build --release -p translated-jni --target aarch64-linux-android
cp target/aarch64-linux-android/release/libtranslated_jni.so android/app/src/main/jniLibs/arm64-v8a/
# models: see scripts/fetch-models.sh, copy into android/app/src/main/assets/models
gradle -p android assembleDebug
```

Or dispatch `.github/workflows/android.yml`, which does all of that and uploads the APK; pushing a
tag `android-test-*` also attaches it to a pre-release.

The APK is signed with the debug key, so it installs by sideloading and is not suitable for Play.
