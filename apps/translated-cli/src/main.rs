//! Translate one piece of text from the command line.
//!
//! It exists for two reasons: it is the end-to-end check that the models and the engine work,
//! on any platform, without a window; and it gives a user a way to test a model when the
//! window misbehaves.
//!
//! Usage: translated-cli [--models DIR] <text>      (or text on stdin)

use std::io::Read;
use translated_core::{detect_direction, Direction, EngineError, Language, TranslationEngine, Translator};

struct FxEngine {
    en_ar: Option<fxtranslate::engine::Engine>,
    ar_en: Option<fxtranslate::engine::Engine>,
}

impl FxEngine {
    fn load(dir: &std::path::Path) -> Self {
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
    fn is_ready(&self) -> bool {
        self.en_ar.is_some() && self.ar_en.is_some()
    }
}

fn main() {
    let mut args: Vec<String> = std::env::args().skip(1).collect();
    // Same rule as the window: models live in a `models` folder next to the program, so a
    // shortcut or a double-click works from any working directory.
    let mut models = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()))
        .unwrap_or_default()
        .join("models");
    if args.len() >= 2 && args[0] == "--models" {
        models = std::path::PathBuf::from(args[1].clone());
        args.drain(0..2);
    }
    let mut text = args.join(" ");
    if text.trim().is_empty() {
        let mut buf = String::new();
        let _ = std::io::stdin().read_to_string(&mut buf);
        text = buf;
    }
    if text.trim().is_empty() {
        eprintln!("usage: translated-cli [--models DIR] <text>");
        std::process::exit(2);
    }
    let engine = FxEngine::load(&models);
    if !engine.is_ready() {
        eprintln!("models not found in {}. Expected enar/ and aren/ subfolders; run fetch-models.sh.", models.display());
        std::process::exit(1);
    }
    let direction = detect_direction(&text);
    let mut translator = Translator::new(engine, 64);
    match translator.translate(&text, direction) {
        Ok(t) => println!("{}", t.text),
        Err(e) => {
            eprintln!("translation failed: {e}");
            std::process::exit(1);
        }
    }
}
