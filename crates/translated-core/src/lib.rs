//! Translation core for Translated.
//!
//! One interface for every engine (`TranslationEngine`), one place that decides
//! direction, cleans text and caches results. The Windows app, the tests and any
//! future engine all go through `Translator`.
//!
//! Nothing here knows about pointers, hotkeys or windows. That keeps the core
//! testable on any machine, which matters because the engines themselves need a
//! model file to do anything real.

use std::collections::HashMap;

/// The two languages the first version ships.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Language {
    English,
    Arabic,
}

impl Language {
    pub fn code(self) -> &'static str {
        match self {
            Language::English => "en",
            Language::Arabic => "ar",
        }
    }
}

/// A direction is source to target. English to Arabic is the default the user asked for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Direction {
    pub from: Language,
    pub to: Language,
}

impl Direction {
    pub const EN_AR: Direction = Direction { from: Language::English, to: Language::Arabic };
    pub const AR_EN: Direction = Direction { from: Language::Arabic, to: Language::English };

    pub fn new(from: Language, to: Language) -> Self {
        Direction { from, to }
    }

    /// The default direction: English to Arabic.
    pub fn default_direction() -> Self {
        Direction::EN_AR
    }

    pub fn swapped(self) -> Self {
        Direction { from: self.to, to: self.from }
    }

    pub fn key(self) -> &'static str {
        match (self.from, self.to) {
            (Language::English, Language::Arabic) => "en-ar",
            (Language::Arabic, Language::English) => "ar-en",
            _ => "same",
        }
    }
}

/// What an engine returns or fails with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineError {
    /// The model is not loaded yet, or its files are missing.
    NotLoaded(String),
    /// The engine ran but produced nothing usable.
    Empty,
    /// Anything the engine wants to report as a plain failure.
    Failed(String),
}

impl std::fmt::Display for EngineError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EngineError::NotLoaded(m) => write!(f, "engine not loaded: {m}"),
            EngineError::Empty => write!(f, "engine returned an empty translation"),
            EngineError::Failed(m) => write!(f, "engine failed: {m}"),
        }
    }
}

impl std::error::Error for EngineError {}

/// The single interface every translation engine implements.
///
/// `translate` takes already-cleaned text and a resolved direction. Engines do not
/// decide direction, do not cache and do not touch the clipboard.
///
/// Deliberately not `Send + Sync`: the accelerated int8 GEMM in the Bergamot engine holds a
/// raw pointer, and the app calls the engine from the thread that owns the window. If a
/// background translation thread is added later, that bound belongs on the wrapper, not here.
pub trait TranslationEngine {
    fn translate(&self, text: &str, direction: Direction) -> Result<String, EngineError>;

    /// Short name used in logs and in the UI's "which engine" line.
    fn name(&self) -> &str;

    /// True when the engine has its model files and can answer without network.
    fn is_ready(&self) -> bool {
        true
    }
}

/// Limits applied before an engine sees text. A bubble translates a word, a line or
/// a paragraph, never a whole document.
pub const MAX_INPUT_CHARS: usize = 2000;

/// Collapses runs of whitespace and trims. Models tokenise noise like newlines and
/// tabs badly, and the difference shows up in the Arabic output.
pub fn normalize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut last_was_space = true;
    for ch in text.chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                out.push(' ');
                last_was_space = true;
            }
        } else {
            out.push(ch);
            last_was_space = false;
        }
    }
    let trimmed = out.trim_end();
    if trimmed.chars().count() > MAX_INPUT_CHARS {
        trimmed.chars().take(MAX_INPUT_CHARS).collect()
    } else {
        trimmed.to_string()
    }
}

/// Arabic script covers U+0600..U+06FF, plus presentation forms and supplement blocks.
/// Counting letters is enough to tell which way a short piece of text should go.
pub fn is_mostly_arabic(text: &str) -> bool {
    let mut arabic = 0usize;
    let mut latin = 0usize;
    for ch in text.chars() {
        let c = ch as u32;
        if (0x0600..=0x06FF).contains(&c)
            || (0x0750..=0x077F).contains(&c)
            || (0xFB50..=0xFDFF).contains(&c)
            || (0xFE70..=0xFEFF).contains(&c)
        {
            arabic += 1;
        } else if ch.is_ascii_alphabetic() {
            latin += 1;
        }
    }
    arabic > latin
}

/// Picks the direction for text the user did not label. Arabic in, English out;
/// anything else goes English to Arabic, which is the default.
pub fn detect_direction(text: &str) -> Direction {
    if is_mostly_arabic(text) {
        Direction::AR_EN
    } else {
        Direction::EN_AR
    }
}

/// What the UI shows for one translation, including where it came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Translation {
    pub text: String,
    pub direction: Direction,
    pub from_cache: bool,
    pub engine: String,
}

/// Wraps an engine with direction handling and a bounded cache.
///
/// The cache matters for the product: hovering the same word twice, or the subtitle
/// window repeating a line, should not cost another decode.
pub struct Translator<E: TranslationEngine> {
    engine: E,
    cache: HashMap<(Direction, String), String>,
    order: Vec<(Direction, String)>,
    capacity: usize,
}

impl<E: TranslationEngine> Translator<E> {
    pub fn new(engine: E, capacity: usize) -> Self {
        Translator { engine, cache: HashMap::new(), order: Vec::new(), capacity: capacity.max(1) }
    }

    pub fn engine(&self) -> &E {
        &self.engine
    }

    /// Translate with the direction chosen by the caller.
    pub fn translate(&mut self, text: &str, direction: Direction) -> Result<Translation, EngineError> {
        self.translate_inner(text, Some(direction))
    }

    /// Translate with the direction detected from the text.
    pub fn translate_auto(&mut self, text: &str) -> Result<Translation, EngineError> {
        self.translate_inner(text, None)
    }

    fn translate_inner(&mut self, text: &str, forced: Option<Direction>) -> Result<Translation, EngineError> {
        let clean = normalize(text);
        if clean.is_empty() {
            return Err(EngineError::Empty);
        }
        let direction = forced.unwrap_or_else(|| detect_direction(&clean));
        if direction.from == direction.to {
            return Err(EngineError::Failed("source and target are the same language".into()));
        }
        let key = (direction, clean.clone());
        if let Some(hit) = self.cache.get(&key) {
            return Ok(Translation {
                text: hit.clone(),
                direction,
                from_cache: true,
                engine: self.engine.name().to_string(),
            });
        }
        let out = self.engine.translate(&clean, direction)?;
        let out = out.trim().to_string();
        if out.is_empty() {
            return Err(EngineError::Empty);
        }
        self.insert(key, out.clone());
        Ok(Translation { text: out, direction, from_cache: false, engine: self.engine.name().to_string() })
    }

    fn insert(&mut self, key: (Direction, String), value: String) {
        if self.cache.len() >= self.capacity {
            if let Some(oldest) = self.order.first().cloned() {
                self.order.remove(0);
                self.cache.remove(&oldest);
            }
        }
        self.order.push(key.clone());
        self.cache.insert(key, value);
    }

    pub fn cached_entries(&self) -> usize {
        self.cache.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A stand-in engine: deterministic output, counts calls, can be told to fail.
    struct Stub {
        calls: Arc<AtomicUsize>,
        fail: bool,
    }

    impl Stub {
        fn new() -> (Self, Arc<AtomicUsize>) {
            let calls = Arc::new(AtomicUsize::new(0));
            (Stub { calls: calls.clone(), fail: false }, calls)
        }
        fn failing() -> Self {
            Stub { calls: Arc::new(AtomicUsize::new(0)), fail: true }
        }
    }

    impl TranslationEngine for Stub {
        fn translate(&self, text: &str, direction: Direction) -> Result<String, EngineError> {
            self.calls.fetch_add(1, Ordering::SeqCst);
            if self.fail {
                return Err(EngineError::NotLoaded("no model".into()));
            }
            Ok(format!("[{}] {}", direction.key(), text))
        }
        fn name(&self) -> &str {
            "stub"
        }
    }

    #[test]
    fn default_direction_is_english_to_arabic() {
        assert_eq!(Direction::default_direction(), Direction::EN_AR);
        assert_eq!(Direction::EN_AR.key(), "en-ar");
        assert_eq!(Direction::AR_EN.key(), "ar-en");
    }

    #[test]
    fn normalize_collapses_whitespace_and_trims() {
        assert_eq!(normalize("  hello \n\t world  "), "hello world");
        assert_eq!(normalize(""), "");
    }

    #[test]
    fn normalize_caps_long_input() {
        let long = "a".repeat(MAX_INPUT_CHARS + 50);
        assert_eq!(normalize(&long).chars().count(), MAX_INPUT_CHARS);
    }

    #[test]
    fn detects_arabic_text() {
        assert_eq!(detect_direction("مرحبا بالعالم"), Direction::AR_EN);
        assert_eq!(detect_direction("hello world"), Direction::EN_AR);
        // Mixed text follows the script that has more letters.
        assert_eq!(detect_direction("قال إن COVID-19 انتشر في مصر بسرعة"), Direction::AR_EN);
    }

    #[test]
    fn translates_and_reports_direction() {
        let (stub, calls) = Stub::new();
        let mut t = Translator::new(stub, 8);
        let out = t.translate("hello", Direction::EN_AR).unwrap();
        assert_eq!(out.text, "[en-ar] hello");
        assert!(!out.from_cache);
        assert_eq!(out.engine, "stub");
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn auto_direction_follows_the_text() {
        let (stub, _) = Stub::new();
        let mut t = Translator::new(stub, 8);
        assert_eq!(t.translate_auto("hello").unwrap().direction, Direction::EN_AR);
        assert_eq!(t.translate_auto("مرحبا").unwrap().direction, Direction::AR_EN);
    }

    #[test]
    fn second_identical_request_comes_from_cache() {
        let (stub, calls) = Stub::new();
        let mut t = Translator::new(stub, 8);
        let first = t.translate("hello", Direction::EN_AR).unwrap();
        let second = t.translate("  hello  ", Direction::EN_AR).unwrap();
        assert!(!first.from_cache);
        assert!(second.from_cache);
        assert_eq!(first.text, second.text);
        assert_eq!(calls.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn cache_is_bounded_and_evicts_oldest() {
        let (stub, calls) = Stub::new();
        let mut t = Translator::new(stub, 2);
        t.translate("one", Direction::EN_AR).unwrap();
        t.translate("two", Direction::EN_AR).unwrap();
        t.translate("three", Direction::EN_AR).unwrap();
        assert_eq!(t.cached_entries(), 2);
        t.translate("one", Direction::EN_AR).unwrap();
        assert_eq!(calls.load(Ordering::SeqCst), 4);
    }

    #[test]
    fn empty_input_is_rejected_without_calling_the_engine() {
        let (stub, calls) = Stub::new();
        let mut t = Translator::new(stub, 4);
        assert_eq!(t.translate("   ", Direction::EN_AR), Err(EngineError::Empty));
        assert_eq!(calls.load(Ordering::SeqCst), 0);
    }

    #[test]
    fn same_language_pair_is_refused() {
        let (stub, _) = Stub::new();
        let mut t = Translator::new(stub, 4);
        let same = Direction::new(Language::Arabic, Language::Arabic);
        assert!(matches!(t.translate("مرحبا", same), Err(EngineError::Failed(_))));
    }

    #[test]
    fn engine_errors_propagate_and_are_not_cached() {
        let mut t = Translator::new(Stub::failing(), 4);
        assert!(matches!(t.translate("hello", Direction::EN_AR), Err(EngineError::NotLoaded(_))));
        assert_eq!(t.cached_entries(), 0);
    }
}
