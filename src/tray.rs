use super::{load, mic::Mic, Speech};
use std::{
    mem::{size_of, zeroed},
    ptr::null_mut,
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const NOTIFY: u32 = WM_APP + 1;
const STOP: u32 = WM_APP + 2;
const STATUS: u32 = WM_APP + 3;
#[test]
fn typing_into_own_edit_control() {
    unsafe {
        let edit = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null_mut(),
            WS_OVERLAPPEDWINDOW | WS_VISIBLE | ES_MULTILINE as u32 | ES_WANTRETURN as u32,
            150,
            150,
            420,
            100,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        assert!(!edit.is_null());
        SetForegroundWindow(edit);
        SetFocus(edit);
        let target = focus();
        assert_eq!(target.1, edit);
        let phrase = "Hello नमस्ते kal meeting";
        type_text(target, phrase).unwrap();
        press_enter(target).unwrap();
        let start = Instant::now();
        let mut buf = [0u16; 128];
        while start.elapsed() < Duration::from_secs(2) {
            let mut msg = zeroed();
            while PeekMessageW(&mut msg, null_mut(), 0, 0, PM_REMOVE) != 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            let len = GetWindowTextW(edit, buf.as_mut_ptr(), 128);
            if String::from_utf16_lossy(&buf[..len as usize]) == format!("{phrase}\r\n") {
                DestroyWindow(edit);
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        DestroyWindow(edit);
        panic!("Typing test failed");
    }
}
const LANGS: [&str; 3] = ["hi", "hi-Deva", "en"];
const LABELS: [&str; 3] = ["Hinglish (Roman)", "Hindi (Devanagari)", "English"];
fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}
unsafe fn focus() -> (HWND, HWND) {
    let mut gui: GUITHREADINFO = zeroed();
    gui.cbSize = size_of::<GUITHREADINFO>() as u32;
    GetGUIThreadInfo(0, &mut gui);
    (GetForegroundWindow(), gui.hwndFocus)
}

fn enter_command(text: &str) -> bool {
    let phrase = text
        .trim_matches(|c: char| c.is_whitespace() || ".,!?।".contains(c))
        .to_lowercase();
    matches!(
        phrase.as_str(),
        "press enter"
            | "एंटर दबाओ"
            | "एंटर दबाएं"
            | "प्रेस एंटर"
            | "enter दबाओ"
            | "enter dabao"
    )
}

#[test]
fn only_exact_commands_submit() {
    assert!(enter_command("Press Enter."));
    assert!(enter_command("एंटर दबाओ।"));
    assert!(!enter_command("Please press enter now"));
    assert!(!enter_command("Enter"));
}

unsafe fn type_text(target: (HWND, HWND), text: &str) -> Result<(), String> {
    if text.is_empty() {
        return Err("No speech detected".into());
    }
    let mut events = Vec::new();
    for unit in text.replace(['\r', '\n', '\t'], " ").encode_utf16() {
        for flags in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
            let mut input: INPUT = zeroed();
            input.r#type = INPUT_KEYBOARD;
            input.Anonymous.ki.wScan = unit;
            input.Anonymous.ki.dwFlags = flags;
            events.push(input);
        }
    }
    send_events(target, &events)
}

unsafe fn press_enter(target: (HWND, HWND)) -> Result<(), String> {
    let mut keys: [INPUT; 2] = zeroed();
    for key in &mut keys {
        key.r#type = INPUT_KEYBOARD;
        key.Anonymous.ki.wVk = VK_RETURN;
    }
    keys[1].Anonymous.ki.dwFlags = KEYEVENTF_KEYUP;
    send_events(target, &keys)
}

unsafe fn send_events(target: (HWND, HWND), events: &[INPUT]) -> Result<(), String> {
    if target.0.is_null()
        || focus() != target
        || [VK_CONTROL, VK_MENU, VK_LWIN, VK_RWIN]
            .iter()
            .any(|&key| GetAsyncKeyState(key as i32) < 0)
    {
        return Err("Focus or modifiers changed. Dictation cancelled.".into());
    }
    if SendInput(
        events.len() as u32,
        events.as_ptr(),
        size_of::<INPUT>() as i32,
    ) != events.len() as u32
    {
        return Err("Windows blocked typing into this window".into());
    }
    Ok(())
}
unsafe fn menu(window: HWND, mode: usize) -> usize {
    let menu = CreatePopupMenu();
    for (i, label) in LABELS.iter().enumerate() {
        AppendMenuW(
            menu,
            if mode == i { MF_CHECKED } else { MF_STRING },
            i + 1,
            wide(label).as_ptr(),
        );
    }
    AppendMenuW(menu, MF_SEPARATOR, 0, null_mut());
    AppendMenuW(menu, MF_STRING, 4, wide("Exit Tiny Talk").as_ptr());
    let mut point = zeroed();
    GetCursorPos(&mut point);
    SetForegroundWindow(window);
    let selection = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_RIGHTBUTTON,
        point.x,
        point.y,
        0,
        window,
        null_mut(),
    );
    DestroyMenu(menu);
    selection as usize
}
unsafe fn show(window: HWND, text: &str) {
    let cropped: String = text
        .chars()
        .rev()
        .take(65)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    SetWindowTextW(window, wide(&cropped).as_ptr());
    ShowWindow(window, SW_SHOWNOACTIVATE);
    windows_sys::Win32::Graphics::Gdi::UpdateWindow(window);
}
unsafe fn dictate(
    preview: HWND,
    mode: usize,
    target: (HWND, HWND),
    test: bool,
) -> Result<(), String> {
    let mut mic = Mic::start()?;
    let started = Instant::now();
    show(preview, &format!("Listening - {}", LABELS[mode]));
    let lang = LANGS[mode];
    let models = load(lang)?;
    let mut speech = Speech::new(&models, lang)?;
    let mut last = String::new();
    let mut heard = false;
    let mut silence = 0;
    let mut space = false;
    let mut total = 0;
    loop {
        let release = if test {
            started.elapsed() >= Duration::from_secs(2)
        } else {
            let mut hotkey = zeroed();
            PeekMessageW(&mut hotkey, null_mut(), WM_HOTKEY, WM_HOTKEY, PM_REMOVE) != 0
        };
        if !test && focus() != target {
            return Err("Focus changed. Dictation cancelled.".into());
        }
        let mut msg = zeroed();
        if PeekMessageW(&mut msg, null_mut(), STOP, STOP, PM_NOREMOVE) != 0
            || (PeekMessageW(&mut msg, null_mut(), NOTIFY, NOTIFY, PM_REMOVE) != 0
                && matches!(msg.lParam as u32, WM_LBUTTONUP | WM_RBUTTONUP))
        {
            if msg.message == NOTIFY {
                PostMessageW(msg.hwnd, NOTIFY, msg.wParam, msg.lParam);
            }
            return Ok(());
        }
        if PeekMessageW(&mut msg, null_mut(), STATUS, STATUS, PM_REMOVE) != 0 {
            last.clear();
        }
        let audio = mic.read(release)?;
        total += audio.len();
        if !audio.is_empty() || release {
            let mut text = String::new();
            for frame in audio.chunks(640) {
                text = speech.feed(frame, false);
                if speech.session.speaking() {
                    heard = true;
                    silence = 0;
                } else {
                    silence += frame.len();
                }
            }
            if test && release {
                return std::fs::write(".test/mic.txt", format!("{total} samples"))
                    .map_err(|e| e.to_string());
            }
            if !test && (release || (heard && silence >= 12800)) {
                text = speech.feed(&[], true);
                let deadline = Instant::now() + Duration::from_secs(3);
                while GetAsyncKeyState(VK_CONTROL as i32) < 0 && Instant::now() < deadline {
                    show(preview, "Release Ctrl to type");
                    std::thread::sleep(Duration::from_millis(30));
                }
                if enter_command(&speech.committed) {
                    press_enter(target)?;
                    space = false;
                } else if !text.is_empty() {
                    if space {
                        text.insert(0, ' ');
                    }
                    type_text(target, &text)?;
                    space = true;
                }
                if release {
                    return Ok(());
                }
                speech = Speech::new(&models, lang)?;
                heard = false;
                silence = 0;
                text.clear();
            }
            let status = if heard {
                format!("Speaking | {text}")
            } else {
                format!("Mic ON | {} | Ctrl + Space to stop", LABELS[mode])
            };
            if last != status {
                show(preview, &status);
                last = status
            }
        }
        std::thread::sleep(Duration::from_millis(20));
    }
}

pub fn run(arg: Option<&str>) {
    unsafe {
        let class = wide("STATIC");
        let title = wide("TinyTalk.Local.9A732");
        let existing = FindWindowW(class.as_ptr(), title.as_ptr());
        if arg == Some("--stop") {
            if !existing.is_null() {
                PostMessageW(existing, STOP, 0, 0);
            }
            return;
        }
        if !existing.is_null() {
            PostMessageW(existing, STATUS, 0, 0);
            return;
        }
        let window = CreateWindowExW(
            0,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        let preview = CreateWindowExW(
            WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TOPMOST,
            class.as_ptr(),
            null_mut(),
            WS_POPUP | WS_BORDER | 0x281,
            (GetSystemMetrics(SM_CXSCREEN) - 540) / 2,
            GetSystemMetrics(SM_CYSCREEN) - 130,
            540,
            42,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        );
        if arg == Some("--mic-test") {
            if let Err(e) = dictate(preview, 0, focus(), true) {
                let _ = std::fs::write(".test/mic.txt", e);
            }
            return;
        }
        let mut icon: NOTIFYICONDATAW = zeroed();
        icon.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        icon.hWnd = window;
        icon.uID = 1;
        icon.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        icon.uCallbackMessage = NOTIFY;
        icon.hIcon = LoadIconW(null_mut(), IDI_INFORMATION);
        let tip = wide("Tiny Talk - Ctrl + Space toggles listening. Right-click for languages.");
        icon.szTip[..tip.len()].copy_from_slice(&tip);
        if window.is_null()
            || preview.is_null()
            || RegisterHotKey(window, 1, MOD_CONTROL | MOD_NOREPEAT, VK_SPACE as u32) == 0
            || Shell_NotifyIconW(NIM_ADD, &icon) == 0
        {
            MessageBoxW(
                null_mut(),
                wide("Could not register Ctrl + Space or create the tray icon.").as_ptr(),
                title.as_ptr(),
                MB_ICONERROR,
            );
            return;
        }
        let mut mode = 0;
        PostMessageW(window, STATUS, 0, 0);
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                STOP | WM_CLOSE => break,
                STATUS => {
                    show(
                        preview,
                        &format!("Tiny Talk ready | {} | Ctrl + Space", LABELS[mode]),
                    );
                    SetTimer(window, 1, 3000, None);
                }
                NOTIFY if matches!(msg.lParam as u32, WM_RBUTTONUP | WM_LBUTTONUP) => {
                    match menu(window, mode) {
                        4 => break,
                        n @ 1..=3 => mode = n - 1,
                        _ => (),
                    }
                }
                WM_HOTKEY => {
                    KillTimer(window, 1);
                    match dictate(preview, mode, focus(), false) {
                        Ok(()) => {
                            show(preview, "Mic OFF | Ctrl + Space to start");
                            SetTimer(window, 1, 1500, None);
                        }
                        Err(e) => {
                            show(preview, &e);
                            SetTimer(window, 1, 2400, None);
                        }
                    }
                }
                WM_TIMER => {
                    KillTimer(window, 1);
                    ShowWindow(preview, SW_HIDE);
                }
                _ => {
                    TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
            }
        }
        Shell_NotifyIconW(NIM_DELETE, &icon);
        UnregisterHotKey(window, 1);
        DestroyWindow(preview);
        DestroyWindow(window);
    }
}
