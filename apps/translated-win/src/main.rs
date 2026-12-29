//! Translated for Windows, first test build.
//!
//! Deliberately plain: one window, two buttons, one label, no styling. The point is
//! to let the owner feel the hotkey and the Arabic bubble before any design work.
//! Everything that is not the interface lives in translated-core.
//!
//! What works in this build: a global hotkey (Ctrl+Alt+T), reading text from the
//! clipboard, translating it through the core, and a frameless bubble that appears
//! next to the pointer and closes itself. What does not exist yet: reading the text
//! under the pointer, OCR, speech, tray icon, model download.

#[cfg(not(windows))]
fn main() {
    eprintln!("translated-win builds for the windows target only");
}

#[cfg(windows)]
mod app {
    use std::cell::RefCell;
    use translated_core::{Direction, EngineError, Language, Translation, TranslationEngine, Translator};
    use windows::core::{w, PCWSTR};
    use windows::Win32::Foundation::{COLORREF, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
    use windows::Win32::Graphics::Gdi::{
        BeginPaint, CreateSolidBrush, DeleteObject, EndPaint, FillRect, InvalidateRect, SetBkMode,
        SetTextColor, TextOutW, TRANSPARENT, HBRUSH, HGDIOBJ, PAINTSTRUCT,
    };
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::DataExchange::{CloseClipboard, GetClipboardData, OpenClipboard};
    use windows::Win32::System::Memory::{GlobalLock, GlobalUnlock};
    use windows::Win32::UI::Input::KeyboardAndMouse::{
        GetAsyncKeyState, RegisterHotKey, UnregisterHotKey, MOD_ALT, MOD_CONTROL, MOD_NOREPEAT, VK_T,
    };
    use windows::Win32::UI::WindowsAndMessaging::*;

    const HOTKEY_ID: i32 = 1;
    const TIMER_CLOSE_BUBBLE: usize = 1;
    const BUBBLE_CLASS: PCWSTR = w!("TranslatedBubble");
    const MAIN_CLASS: PCWSTR = w!("TranslatedMain");

    const ID_TRANSLATE: usize = 101;
    const ID_THEME: usize = 102;
    const WM_APP_TRANSLATE: u32 = WM_APP + 1;

    /// The real engine: Mozilla's Bergamot models run by `fxtranslate`, a pure-Rust port
    /// of the Firefox Translations engine. It reads `*.intgemm.alphas.bin` directly, so
    /// there is no C++ and no separate runtime.
    struct FxEngine {
        en_ar: Option<fxtranslate::engine::Engine>,
        ar_en: Option<fxtranslate::engine::Engine>,
        problem: Option<String>,
    }

    impl FxEngine {
        /// Looks for the models next to the executable, in `models/enar` and `models/aren`.
        fn load() -> Self {
            let base = std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(|d| d.to_path_buf()))
                .unwrap_or_default()
                .join("models");
            let load_one = |sub: &str, model: &str, vocab: &str| {
                let dir = base.join(sub);
                fxtranslate::engine::Engine::load(dir.join(model), dir.join(vocab), dir.join(vocab))
            };
            let en_ar = load_one("enar", "model.enar.intgemm.alphas.bin", "vocab.enar.spm");
            let ar_en = load_one("aren", "model.aren.intgemm.alphas.bin", "vocab.aren.spm");
            let mut problem = None;
            if en_ar.is_err() && ar_en.is_err() {
                problem = Some(format!(
                    "no models found next to the program (looked in {}). Put the Bergamot enar and aren folders there.",
                    base.display()
                ));
            }
            FxEngine {
                en_ar: en_ar.ok(),
                ar_en: ar_en.ok(),
                problem,
            }
        }
    }

    impl TranslationEngine for FxEngine {
        fn translate(&self, text: &str, direction: Direction) -> Result<String, EngineError> {
            let engine: Option<&fxtranslate::engine::Engine> = match (direction.from, direction.to) {
                (Language::English, Language::Arabic) => self.en_ar.as_ref(),
                (Language::Arabic, Language::English) => self.ar_en.as_ref(),
                _ => None,
            };
            match engine {
                Some(e) => Ok(e.translate(text)),
                None => Err(EngineError::NotLoaded(
                    self.problem.clone().unwrap_or_else(|| "model for this direction is missing".into()),
                )),
            }
        }
        fn name(&self) -> &str {
            "bergamot-fx"
        }
        fn is_ready(&self) -> bool {
            self.en_ar.is_some() && self.ar_en.is_some()
        }
    }

    #[derive(Clone, Copy, PartialEq)]
    enum Theme {
        Light,
        Dark,
    }

    struct State {
        theme: Theme,
        translator: Translator<FxEngine>,
        last: Option<Translation>,
        bubble: HWND,
        main: HWND,
    }

    thread_local! {
        static STATE: RefCell<Option<State>> = const { RefCell::new(None) };
    }

    fn theme_colors(theme: Theme) -> (COLORREF, COLORREF) {
        match theme {
            Theme::Light => (COLORREF(0x00F5_F5F5), COLORREF(0x0020_2020)),
            Theme::Dark => (COLORREF(0x0020_2020), COLORREF(0x00F0_F0F0)),
        }
    }

    pub fn run() {
        unsafe {
            let hinstance = GetModuleHandleW(None).unwrap();

            let bubble_class = WNDCLASSW {
                lpfnWndProc: Some(bubble_proc),
                hInstance: hinstance.into(),
                lpszClassName: BUBBLE_CLASS,
                hbrBackground: HBRUSH(std::ptr::null_mut()),
                ..Default::default()
            };
            RegisterClassW(&bubble_class);

            let main_class = WNDCLASSW {
                lpfnWndProc: Some(main_proc),
                hInstance: hinstance.into(),
                lpszClassName: MAIN_CLASS,
                hbrBackground: HBRUSH(std::ptr::null_mut()),
                ..Default::default()
            };
            RegisterClassW(&main_class);

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE(0),
                MAIN_CLASS,
                w!("Translated - test build"),
                WS_OVERLAPPEDWINDOW | WS_VISIBLE,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                520,
                320,
                None,
                None,
                hinstance,
                None,
            )
            .unwrap();

            let _ = RegisterHotKey(hwnd, HOTKEY_ID, MOD_CONTROL | MOD_ALT | MOD_NOREPEAT, VK_T.0 as u32);

            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).as_bool() {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let _ = UnregisterHotKey(hwnd, HOTKEY_ID);
        }
    }

    fn clipboard_text() -> String {
        unsafe {
            if OpenClipboard(None).is_err() {
                return String::new();
            }
            let mut out = String::new();
            if let Ok(handle) = GetClipboardData(13) {
                // CF_UNICODETEXT
                let ptr = GlobalLock(HGLOBAL(handle.0));
                if !ptr.is_null() {
                    let wide = ptr as *const u16;
                    let mut len = 0usize;
                    while *wide.add(len) != 0 && len < 100_000 {
                        len += 1;
                    }
                    out = String::from_utf16_lossy(std::slice::from_raw_parts(wide, len));
                    let _ = GlobalUnlock(HGLOBAL(handle.0));
                }
            }
            let _ = CloseClipboard();
            out
        }
    }

    unsafe fn cursor_pos() -> POINT {
        let mut p = POINT::default();
        let _ = GetCursorPos(&mut p);
        p
    }

    unsafe fn translate_now(main: HWND) {
        let text = clipboard_text();
        STATE.with(|s| {
            let mut guard = s.borrow_mut();
            let state = guard.as_mut().unwrap();
            let result = if text.trim().is_empty() {
                Err(EngineError::Empty)
            } else {
                state.translator.translate_auto(&text)
            };
            match result {
                Ok(t) => {
                    state.last = Some(t.clone());
                    show_bubble(state.bubble, &t.text);
                }
                Err(e) => {
                    state.last = None;
                    show_bubble(state.bubble, &format!("nothing to translate ({e})"));
                }
            }
            let _ = InvalidateRect(main, None, true);
        });
    }

    unsafe fn show_bubble(bubble: HWND, text: &str) {
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        wide.push(0);
        SetWindowTextW(bubble, PCWSTR(wide.as_ptr()));
        let p = cursor_pos();
        let width = 420i32;
        let height = 120i32;
        SetWindowPos(bubble, HWND_TOPMOST, p.x + 16, p.y + 20, width, height, SWP_SHOWWINDOW | SWP_NOACTIVATE);
        SetTimer(bubble, TIMER_CLOSE_BUBBLE, 6000, None);
    }

    unsafe extern "system" fn main_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_CREATE => {
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("BUTTON"),
                    w!("Translate clipboard  (Ctrl+Alt+T)"),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                    20,
                    20,
                    300,
                    32,
                    hwnd,
                    HMENU(ID_TRANSLATE as *mut std::ffi::c_void),
                    GetModuleHandleW(None).unwrap(),
                    None,
                );
                CreateWindowExW(
                    WINDOW_EX_STYLE(0),
                    w!("BUTTON"),
                    w!("Switch light / dark"),
                    WS_CHILD | WS_VISIBLE | WINDOW_STYLE(BS_PUSHBUTTON as u32),
                    20,
                    64,
                    300,
                    32,
                    hwnd,
                    HMENU(ID_THEME as *mut std::ffi::c_void),
                    GetModuleHandleW(None).unwrap(),
                    None,
                );
                let bubble = CreateWindowExW(
                    WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                    BUBBLE_CLASS,
                    w!(""),
                    WS_POPUP,
                    0,
                    0,
                    420,
                    120,
                    None,
                    None,
                    GetModuleHandleW(None).unwrap(),
                    None,
                )
                .unwrap();
                STATE.with(|s| {
                    *s.borrow_mut() = Some(State {
                        theme: Theme::Dark,
                        translator: Translator::new(FxEngine::load(), 512),
                        last: None,
                        bubble,
                        main: hwnd,
                    });
                });
                LRESULT(0)
            }
            WM_COMMAND => {
                let id = wparam.0 & 0xffff;
                if id == ID_TRANSLATE {
                    translate_now(hwnd);
                } else if id == ID_THEME {
                    STATE.with(|s| {
                        let mut guard = s.borrow_mut();
                        let state = guard.as_mut().unwrap();
                        state.theme = match state.theme {
                            Theme::Light => Theme::Dark,
                            Theme::Dark => Theme::Light,
                        };
                    });
                    let _ = InvalidateRect(hwnd, None, true);
                }
                LRESULT(0)
            }
            WM_HOTKEY => {
                if wparam.0 as i32 == HOTKEY_ID {
                    translate_now(hwnd);
                }
                LRESULT(0)
            }
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                STATE.with(|s| {
                    let guard = s.borrow();
                    let state = match guard.as_ref() {
                        Some(s) => s,
                        None => return,
                    };
                    let (bg, fg) = theme_colors(state.theme);
                    let mut rc = RECT::default();
                    let _ = GetClientRect(hwnd, &mut rc);
                    let brush = CreateSolidBrush(bg);
                    FillRect(hdc, &rc, brush);
                    let _ = DeleteObject(HGDIOBJ(brush.0));
                    SetBkMode(hdc, TRANSPARENT);
                    SetTextColor(hdc, fg);
                    let mut text = match &state.last {
                        Some(t) => format!("{}\n\n({}, {})", t.text, t.direction.key(), if t.from_cache { "cache" } else { "engine" }),
                        None => "Clipboard text appears here, in Arabic.".to_string(),
                    };
                    let mut wide: Vec<u16> = text.encode_utf16().collect();
                    let mut draw_rc = RECT { left: 20, top: 120, right: rc.right - 20, bottom: rc.bottom - 10 };
                    TextOutW(hdc, 20, 120, &wide);
                    let _ = draw_rc;
                    text.clear();
                    let _ = EndPaint(hwnd, &ps);
                });
                LRESULT(0)
            }
            WM_DESTROY => {
                PostQuitMessage(0);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    unsafe extern "system" fn bubble_proc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        match msg {
            WM_PAINT => {
                let mut ps = PAINTSTRUCT::default();
                let hdc = BeginPaint(hwnd, &mut ps);
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let brush = CreateSolidBrush(COLORREF(0x0020_2020));
                FillRect(hdc, &rc, brush);
                let _ = DeleteObject(HGDIOBJ(brush.0));
                SetBkMode(hdc, TRANSPARENT);
                SetTextColor(hdc, COLORREF(0x00F0_F0F0));
                let len = GetWindowTextLengthW(hwnd) as usize;
                let mut buf = vec![0u16; len + 1];
                GetWindowTextW(hwnd, &mut buf);
                TextOutW(hdc, 12, 12, &buf[..len]);
                let _ = EndPaint(hwnd, &ps);
                LRESULT(0)
            }
            WM_TIMER => {
                let _ = KillTimer(hwnd, TIMER_CLOSE_BUBBLE);
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            WM_LBUTTONDOWN => {
                let _ = ShowWindow(hwnd, SW_HIDE);
                LRESULT(0)
            }
            _ => DefWindowProcW(hwnd, msg, wparam, lparam),
        }
    }

    #[allow(dead_code)]
    fn pressed(vk: i32) -> bool {
        unsafe { GetAsyncKeyState(vk) & 0x8000u16 as i16 != 0 }
    }

    #[allow(dead_code)]
    fn language_name(l: Language) -> &'static str {
        match l {
            Language::English => "English",
            Language::Arabic => "Arabic",
        }
    }
}

#[cfg(windows)]
fn main() {
    app::run();
}
