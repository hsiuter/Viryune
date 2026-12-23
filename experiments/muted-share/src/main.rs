#![windows_subsystem = "windows"]
//! Does a Discord window share hear a session that is muted on this PC?
mod audio;
mod child;
mod endpoint;
mod selftest;

use std::{
    sync::{atomic::Ordering::*, Mutex},
    thread,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::Gdi::*,
        System::LibraryLoader::GetModuleHandleW,
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};

static STATE: audio::State = audio::State::new();
static SOURCE: Mutex<Option<child::Source>> = Mutex::new(None);
const TITLE: PCWSTR = w!("Viryune 靜音分享測試");
const fn rgb(r: u32, g: u32, b: u32) -> COLORREF {
    COLORREF(r | g << 8 | b << 16)
}
const BACK: COLORREF = rgb(16, 20, 38);
const TEXT: COLORREF = rgb(232, 236, 250);
const DIM: COLORREF = rgb(150, 160, 190);
const GOOD: COLORREF = rgb(130, 225, 190);
const WARN: COLORREF = rgb(255, 196, 110);

fn lines() -> Vec<(i32, COLORREF, String)> {
    let s = &STATE;
    let want = s.want_mute.load(Acquire);
    let muted = s.muted.load(Acquire);
    let running = s.running.load(Acquire);
    let source = SOURCE.lock().unwrap().as_ref().map(|c| (c.launcher, c.alive()));
    let mode = match (running, want, muted) {
        _ if source == Some((false, true)) => (GOOD, "模式 C　子程序發聲（正式測試）"),
        _ if source == Some((true, true)) => (GOOD, "模式 D　啟動器已關閉，遊戲發聲"),
        _ if source.is_some() => (WARN, "發聲程序已結束"),
        (false, ..) => (WARN, "尚未播放"),
        (_, true, true) => (GOOD, "模式 A　本機靜音（正式測試）"),
        (_, false, false) => (WARN, "模式 B　本機有聲（對照組）"),
        _ => (WARN, "正在切換靜音狀態"),
    };
    let tone = match s.side.load(Relaxed) {
        _ if source.is_some() => "由另一個程序播放",
        1 => "左聲道　低音",
        2 => "右聲道　高音",
        3 => "左右交接",
        _ => "間隔",
    };
    let seen = |now: bool, ever: bool| match (now, ever) {
        (true, _) => (GOOD, "是"),
        (false, true) => (WARN, "目前否，先前曾是"),
        _ => (DIM, "否"),
    };
    let dll = seen(s.hook_loaded.load(Relaxed), s.hook_seen.load(Relaxed));
    let patch = seen(s.audio_patched.load(Relaxed), s.patch_seen.load(Relaxed));
    let mut v = vec![
        (30, mode.0, mode.1.into()),
        (22, TEXT, format!("測試音　{tone}")),
        (16, DIM, format!("輸出裝置　{}", s.device.lock().unwrap())),
        (16, DIM, format!("已送出　{} 個取樣幀", s.frames.load(Relaxed))),
        (18, dll.0, format!("Discord hook 已載入本程式　{}", dll.1)),
        (18, patch.0, format!("音訊寫入函式已被攔截　{}", patch.1)),
        (16, TEXT, "A 靜音　B 有聲　C 子程序　D 啟動器　R 重開音訊　Esc 結束".into()),
        (16, DIM, "以觀眾實際聽到的為準，上面的偵測只供參考".into()),
    ];
    let error = s.error.lock().unwrap();
    if !error.is_empty() {
        v.push((16, WARN, format!("錯誤　{error}")));
    }
    v
}

fn select(key: VIRTUAL_KEY) {
    let mut source = SOURCE.lock().unwrap();
    // Dropping the old source closes its pipe, which stops its sound.
    *source = None;
    STATE.want_mute.store(key != VK_B, Release);
    let external = key == VK_C || key == VK_D;
    STATE.idle.store(external, Release);
    let mut error = STATE.error.lock().unwrap();
    error.clear();
    if external {
        match child::Source::start(key == VK_D, level()) {
            Ok(c) => *source = Some(c),
            Err(e) => *error = e.to_string(),
        }
    }
}

/// About -20 dBFS: clear for the viewer, moderate on this PC. `--quiet` is for UI checks.
fn level() -> f32 {
    if std::env::args().any(|a| a == "--quiet") { 32. / 32768. } else { 0.1 }
}

unsafe fn paint(hwnd: HWND) {
    let mut ps = PAINTSTRUCT::default();
    let screen = BeginPaint(hwnd, &mut ps);
    let mut area = RECT::default();
    let _ = GetClientRect(hwnd, &mut area);
    let dc = CreateCompatibleDC(Some(screen));
    let bitmap = CreateCompatibleBitmap(screen, area.right.max(1), area.bottom.max(1));
    let old = SelectObject(dc, bitmap.into());
    let brush = CreateSolidBrush(BACK);
    FillRect(dc, &area, brush);
    let _ = DeleteObject(brush.into());
    SetBkMode(dc, TRANSPARENT);
    let scale = |v: i32| v * GetDpiForWindow(hwnd) as i32 / 96;
    let mut y = scale(24);
    for (size, color, text) in lines() {
        let font = CreateFontW(
            -scale(size), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS,
            CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Microsoft JhengHei UI"),
        );
        let previous = SelectObject(dc, font.into());
        SetTextColor(dc, color);
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let mut r = RECT { left: scale(28), top: y, right: area.right - scale(20), bottom: area.bottom };
        DrawTextW(dc, &mut wide, &mut r, DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS);
        SelectObject(dc, previous);
        let _ = DeleteObject(font.into());
        y += scale(size + 20);
    }
    let _ = BitBlt(screen, 0, 0, area.right, area.bottom, Some(dc), 0, 0, SRCCOPY);
    SelectObject(dc, old);
    let _ = DeleteObject(bitmap.into());
    let _ = DeleteDC(dc);
    let _ = EndPaint(hwnd, &ps);
}

unsafe extern "system" fn window(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_PAINT => paint(hwnd),
        WM_ERASEBKGND => return LRESULT(1),
        WM_TIMER => {
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
        // Bit 30 marks auto-repeat.
        WM_KEYDOWN if lp.0 & (1 << 30) == 0 => match VIRTUAL_KEY(wp.0 as u16) {
            key @ (VK_A | VK_B | VK_C | VK_D) => select(key),
            VK_R => STATE.restart.store(true, Release),
            VK_ESCAPE => {
                let _ = DestroyWindow(hwnd);
            }
            _ => {}
        },
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, wp, lp),
    }
    LRESULT(0)
}

fn main() -> Result<()> {
    if let Some(name) = std::env::args().skip_while(|a| a != "--muted-endpoint").nth(1) {
        let pass = endpoint::run(&STATE, &name).unwrap_or_else(|e| {
            println!("FAIL {e}");
            false
        });
        std::process::exit(!pass as i32);
    }
    if std::env::args().any(|a| a == "--self-test") {
        let pass = selftest::run(&STATE).unwrap_or_else(|e| {
            println!("FAIL {e}");
            false
        });
        std::process::exit(!pass as i32);
    }
    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let instance = GetModuleHandleW(None)?;
        let class = WNDCLASSW {
            lpfnWndProc: Some(window),
            hInstance: instance.into(),
            hCursor: LoadCursorW(None, IDC_ARROW)?,
            lpszClassName: w!("ViryuneMutedShare"),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(Error::from_thread());
        }
        let scale = |v: i32| v * GetDpiForSystem() as i32 / 96;
        let hwnd = CreateWindowExW(
            Default::default(), class.lpszClassName, TITLE, WS_OVERLAPPEDWINDOW | WS_VISIBLE,
            CW_USEDEFAULT, CW_USEDEFAULT, scale(720), scale(460), None, None,
            Some(instance.into()), None,
        )?;
        SetTimer(Some(hwnd), 1, 100, None);
        let player = thread::spawn(|| audio::play(&STATE, level()));
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        *SOURCE.lock().unwrap() = None;
        STATE.stop.store(true, Release);
        let _ = player.join();
    }
    Ok(())
}
