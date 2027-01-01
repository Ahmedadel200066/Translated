//! JNI bridge for the Android app.
//!
//! The Android UI is Android's own (TextView, EditText, share sheet): it renders Arabic and
//! handles right-to-left and the keyboard better than anything we would draw ourselves. This
//! crate only does the part Rust is here for: load the Bergamot models once and translate.
//!
//! Java side:
//!   nativeInit(String modelsDir) -> boolean
//!   nativeTranslate(String text) -> String     (empty string on failure)

use std::path::Path;
use std::sync::{Mutex, OnceLock};
use translated_core::{detect_direction, Direction, EngineError, Language, TranslationEngine, Translator};

use jni::objects::{JClass, JString};
use jni::sys::{jboolean, jstring, JNI_FALSE, JNI_TRUE};
use jni::JNIEnv;

struct FxEngine {
    en_ar: Option<fxtranslate::engine::Engine>,
    ar_en: Option<fxtranslate::engine::Engine>,
}

impl FxEngine {
    fn load(dir: &Path) -> Self {
        let load = |sub: &str, model: &str, vocab: &str| {
            let d = dir.join(sub);
            fxtranslate::engine::Engine::load(d.join(model), d.join(vocab), d.join(vocab))
        };
        FxEngine {
            en_ar: load("enar", "model.enar.intgemm.alphas.bin", "vocab.enar.spm").ok(),
            ar_en: load("aren", "model.aren.intgemm.alphas.bin", "vocab.aren.spm").ok(),
        }
    }
}

impl TranslationEngine for FxEngine {
    fn translate(&self, text: &str, direction: Direction) -> Result<String, EngineError> {
        let engine = match (direction.from, direction.to) {
            (Language::English, Language::Arabic) => self.en_ar.as_ref(),
            (Language::Arabic, Language::English) => self.ar_en.as_ref(),
            _ => None,
        };
        engine
            .map(|e| e.translate(text))
            .ok_or_else(|| EngineError::NotLoaded(format!("no model for {}", direction.key())))
    }
    fn name(&self) -> &str {
        "bergamot-fx"
    }
}

/// The loaded translator, shared with the Java side.
///
/// Wrapped in a newtype with a manual `Send` because the accelerated int8 GEMM keeps its weight
/// buffers behind a raw pointer, which Rust cannot prove safe to move between threads. The
/// invariant we rely on: every use goes through this one `Mutex`, so the engine is never touched
/// by two threads at once, and it is never dropped while a call is in flight.
struct Shared(Translator<FxEngine>);

// SAFETY: see the comment above. Access is serialised by the Mutex in TRANSLATOR.
unsafe impl Send for Shared {}

/// Loaded once per process; Android may kill and restart the process, which just means loading again.
static TRANSLATOR: OnceLock<Mutex<Shared>> = OnceLock::new();

#[no_mangle]
pub extern "system" fn Java_com_ahmedadel_translated_MainActivity_nativeInit(
    mut env: JNIEnv,
    _class: JClass,
    models_dir: JString,
) -> jboolean {
    android_logger::init_once(
        android_logger::Config::default().with_max_level(log::LevelFilter::Info),
    );
    let dir: String = match env.get_string(&models_dir) {
        Ok(s) => s.into(),
        Err(e) => {
            log::error!("models dir is not a string: {e}");
            return JNI_FALSE;
        }
    };
    if TRANSLATOR.get().is_some() {
        return JNI_TRUE;
    }
    let engine = FxEngine::load(Path::new(&dir));
    let ready = engine.en_ar.is_some() && engine.ar_en.is_some();
    log::info!("models in {dir}: en-ar {}, ar-en {}", engine.en_ar.is_some(), engine.ar_en.is_some());
    let _ = TRANSLATOR.set(Mutex::new(Shared(Translator::new(engine, 256))));
    if ready { JNI_TRUE } else { JNI_FALSE }
}

/// Direction modes the Java side passes in.
const MODE_AUTO: i32 = 0;
const MODE_EN_AR: i32 = 1;
const MODE_AR_EN: i32 = 2;

#[no_mangle]
pub extern "system" fn Java_com_ahmedadel_translated_MainActivity_nativeTranslate(
    env: JNIEnv,
    class: JClass,
    text: JString,
) -> jstring {
    translate_with_mode(env, class, text, MODE_AUTO)
}

#[no_mangle]
pub extern "system" fn Java_com_ahmedadel_translated_MainActivity_nativeTranslateMode(
    env: JNIEnv,
    class: JClass,
    text: JString,
    mode: jni::sys::jint,
) -> jstring {
    translate_with_mode(env, class, text, mode)
}

fn translate_with_mode(
    mut env: JNIEnv,
    _class: JClass,
    text: JString,
    mode: i32,
) -> jstring {
    let input: String = match env.get_string(&text) {
        Ok(s) => s.into(),
        Err(e) => {
            log::error!("input is not a string: {e}");
            return env.new_string("").map(|s| s.into_raw()).unwrap_or(std::ptr::null_mut());
        }
    };
    let out = match TRANSLATOR.get() {
        Some(translator) => match translator.lock() {
            Ok(mut guard) => {
                let t = &mut guard.0;
                let direction = match mode {
                    MODE_EN_AR => Direction::EN_AR,
                    MODE_AR_EN => Direction::AR_EN,
                    _ => detect_direction(&input),
                };
                match t.translate(&input, direction) {
                    Ok(translation) => translation.text,
                    Err(e) => {
                        log::error!("translation failed: {e}");
                        String::new()
                    }
                }
            }
            Err(_) => String::new(),
        },
        None => {
            log::error!("nativeTranslate called before nativeInit");
            String::new()
        }
    };
    match env.new_string(out) {
        Ok(s) => s.into_raw(),
        Err(_) => std::ptr::null_mut(),
    }
}
