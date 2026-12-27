//! Desktop-only behaviour: preferences, global hotkeys and a single running copy.
//! The tray itself lives in src-tauri. Nothing here touches video or audio.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::PathBuf,
    sync::{mpsc, Mutex},
    thread::{self, JoinHandle},
    time::Duration,
};
use windows::{
    core::{w, GUID, HSTRING},
    Win32::{
        Foundation::*,
        Globalization::GetUserDefaultUILanguage,
        System::Threading::*,
        UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
    },
};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action {
    Toggle,
    Mute,
    Hide,
}
const ACTIONS: [(Action, &str); 3] =
    [(Action::Toggle, "toggle"), (Action::Mute, "mute"), (Action::Hide, "hide")];

#[derive(Clone, Copy, Debug, PartialEq)]
struct Combo {
    mods: u32,
    key: u32,
}
/// Accepts "Ctrl+Alt+F9". An empty string turns the hotkey off.
fn parse(text: &str) -> Result<Option<Combo>, String> {
    if text.is_empty() {
        return Ok(None);
    }
    let (mut mods, mut key) = (0, None);
    for part in text.split('+') {
        let bit = match part {
            "Ctrl" => MOD_CONTROL.0,
            "Alt" => MOD_ALT.0,
            "Shift" => MOD_SHIFT.0,
            "Win" => MOD_WIN.0,
            _ => {
                if key.replace(code(part).ok_or("不支援這個按鍵")?).is_some() {
                    return Err("只能包含一個主要按鍵".into());
                }
                continue;
            }
        };
        mods |= bit;
    }
    let key = key.ok_or("請加上一個主要按鍵")?;
    // A plain key would be taken away from every game and text field.
    let extra = (0x7C..=0x87).contains(&key); // F13 to F24
    if !extra && mods & (MOD_CONTROL.0 | MOD_ALT.0 | MOD_WIN.0) == 0 {
        return Err("請搭配 Ctrl、Alt 或 Win".into());
    }
    Ok(Some(Combo { mods, key }))
}
fn code(name: &str) -> Option<u32> {
    if let [c @ (b'A'..=b'Z' | b'0'..=b'9')] = name.as_bytes() {
        return Some(*c as u32);
    }
    if let Some(n) = name.strip_prefix('F').and_then(|n| n.parse::<u32>().ok()) {
        // Windows reserves F12 for debuggers.
        return ((1..=24).contains(&n) && n != 12).then_some(0x6F + n);
    }
    Some(match name {
        "PageUp" => 0x21,
        "PageDown" => 0x22,
        "End" => 0x23,
        "Home" => 0x24,
        "Insert" => 0x2D,
        "Delete" => 0x2E,
        _ => return None,
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Close {
    /// Not chosen yet, so the panel asks.
    Ask,
    Tray,
    Quit,
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
struct Settings {
    version: u32,
    close: Close,
    toggle: String,
    mute: String,
    hide: String,
    /// The first-run guide was closed at least once.
    guided: bool,
    /// "zh" or "en". Anything else follows Windows.
    language: String,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            version: 1,
            close: Close::Ask,
            toggle: "Ctrl+Alt+F9".into(),
            mute: "Ctrl+Alt+F10".into(),
            hide: "Ctrl+Alt+F11".into(),
            guided: false,
            language: String::new(),
        }
    }
}
impl Settings {
    fn english(&self) -> bool {
        match self.language.as_str() {
            "en" => true,
            "zh" => false,
            // The low ten bits are the primary language, 4 is Chinese.
            _ => (unsafe { GetUserDefaultUILanguage() }) & 0x3ff != 4,
        }
    }
    fn slot(&mut self, i: usize) -> &mut String {
        [&mut self.toggle, &mut self.mute, &mut self.hide].into_iter().nth(i).unwrap()
    }
    fn text(&self, i: usize) -> &str {
        [&self.toggle, &self.mute, &self.hide][i]
    }
}

enum Task {
    /// Replaces every registration and reports an error per action.
    Apply([Option<Combo>; 3], mpsc::Sender<[Option<String>; 3]>),
    Stop,
}
/// RegisterHotKey belongs to a thread, so one thread owns all registrations.
struct Hotkeys {
    tx: mpsc::Sender<Task>,
    thread: u32,
    worker: Option<JoinHandle<()>>,
}
impl Hotkeys {
    fn new(run: impl Fn(Action) + Send + 'static) -> Self {
        let (tx, rx) = mpsc::channel();
        let (ready, id) = mpsc::channel();
        let worker = thread::spawn(move || unsafe {
            let mut msg = MSG::default();
            // Creates the message queue before anyone posts to it.
            let _ = PeekMessageW(&mut msg, None, 0, 0, PM_NOREMOVE);
            let _ = ready.send(GetCurrentThreadId());
            let clear = || {
                for i in 0..3 {
                    let _ = UnregisterHotKey(None, i);
                }
            };
            while GetMessageW(&mut msg, None, 0, 0).0 > 0 {
                if msg.message == WM_HOTKEY {
                    if let Some((action, _)) = ACTIONS.get(msg.wParam.0) {
                        run(*action);
                    }
                }
                while let Ok(task) = rx.try_recv() {
                    clear();
                    match task {
                        Task::Stop => return,
                        Task::Apply(keys, reply) => {
                            let mut errors = [None, None, None];
                            for (i, key) in keys.into_iter().enumerate() {
                                let Some(k) = key else { continue };
                                let mods = HOT_KEY_MODIFIERS(k.mods) | MOD_NOREPEAT;
                                if let Err(e) = RegisterHotKey(None, i as i32, mods, k.key) {
                                    let taken = e.code() == ERROR_HOTKEY_ALREADY_REGISTERED.to_hresult();
                                    errors[i] = Some(if taken {
                                        "已被其他程式使用".into()
                                    } else {
                                        format!("無法註冊：{}", e.message())
                                    });
                                }
                            }
                            let _ = reply.send(errors);
                        }
                    }
                }
            }
            clear();
        });
        Self { tx, thread: id.recv().unwrap_or(0), worker: Some(worker) }
    }
    fn wake(&self, task: Task) {
        let _ = self.tx.send(task);
        unsafe {
            let _ = PostThreadMessageW(self.thread, WM_APP, WPARAM(0), LPARAM(0));
        }
    }
    fn apply(&self, keys: [Option<Combo>; 3]) -> [Option<String>; 3] {
        let (tx, rx) = mpsc::channel();
        self.wake(Task::Apply(keys, tx));
        rx.recv_timeout(Duration::from_secs(5)).unwrap_or_else(|_| {
            let e = || Some("快捷鍵服務沒有回應".to_string());
            [e(), e(), e()]
        })
    }
}
impl Drop for Hotkeys {
    fn drop(&mut self) {
        self.wake(Task::Stop);
        if let Some(worker) = self.worker.take() {
            if worker.thread().id() != thread::current().id() {
                let _ = worker.join();
            }
        }
    }
}

struct Inner {
    settings: Settings,
    errors: [Option<String>; 3],
    note: String,
    paused: bool,
}
pub struct Desktop {
    path: Option<PathBuf>,
    keys: Hotkeys,
    inner: Mutex<Inner>,
}
impl Desktop {
    pub fn new(run: impl Fn(Action) + Send + 'static) -> Self {
        let path = std::env::var_os("LOCALAPPDATA")
            .map(|d| PathBuf::from(d).join("Viryune").join("settings.toml"));
        Self::open(path, run)
    }
    fn open(path: Option<PathBuf>, run: impl Fn(Action) + Send + 'static) -> Self {
        let mut note = String::new();
        let settings = match path.as_ref().map(fs::read_to_string) {
            Some(Ok(text)) => toml::from_str(&text).unwrap_or_else(|_| {
                note = "桌面設定檔損毀，暫用預設值".into();
                Settings::default()
            }),
            _ => Settings::default(),
        };
        let desktop = Self {
            path,
            keys: Hotkeys::new(run),
            inner: Mutex::new(Inner { settings, errors: [None, None, None], note, paused: false }),
        };
        desktop.register(&mut desktop.inner.lock().unwrap());
        desktop
    }
    fn register(&self, inner: &mut Inner) {
        let mut wrong = [None, None, None];
        let keys = std::array::from_fn(|i| {
            parse(inner.settings.text(i)).unwrap_or_else(|e| {
                wrong[i] = Some(e);
                None
            })
        });
        let failed = self.keys.apply(keys);
        inner.errors = std::array::from_fn(|i| wrong[i].take().or(failed[i].clone()));
    }
    fn save(&self, settings: &Settings) -> Result<(), String> {
        let path = self.path.as_ref().ok_or("找不到使用者資料目錄")?;
        let write = || -> std::io::Result<()> {
            let text = toml::to_string_pretty(settings).map_err(std::io::Error::other)?;
            fs::create_dir_all(path.parent().unwrap())?;
            let id = GUID::new().map_err(std::io::Error::other)?;
            let tmp = path.with_extension(format!("{id:?}.tmp"));
            fs::write(&tmp, text)?;
            fs::rename(&tmp, path).inspect_err(|_| {
                let _ = fs::remove_file(&tmp);
            })
        };
        write().map_err(|e| format!("無法儲存設定：{e}"))
    }
    pub fn close(&self) -> Close {
        self.inner.lock().unwrap().settings.close
    }
    pub fn english(&self) -> bool {
        self.inner.lock().unwrap().settings.english()
    }
    fn set_key(&self, name: &str, text: &str) -> Result<(), String> {
        let i = ACTIONS.iter().position(|a| a.1 == name).ok_or("無效操作")?;
        let combo = parse(text)?;
        let mut inner = self.inner.lock().unwrap();
        let same = |j: usize| parse(inner.settings.text(j)).ok().flatten();
        if combo.is_some() && (0..3).any(|j| j != i && same(j) == combo) {
            return Err("已用於 Viryune 的另一個功能".into());
        }
        let before = inner.settings.clone();
        *inner.settings.slot(i) = text.into();
        self.register(&mut inner);
        let failure = match inner.errors[i].take() {
            Some(e) => Err(e),
            None => self.save(&inner.settings),
        };
        inner.paused = false;
        if failure.is_err() {
            inner.settings = before;
            self.register(&mut inner);
        }
        failure
    }
    fn describe(&self) -> String {
        let inner = self.inner.lock().unwrap();
        let close = match inner.settings.close {
            Close::Ask => "ask",
            Close::Tray => "tray",
            Close::Quit => "quit",
        };
        let mut rows = vec![
            format!("close\t{close}"),
            format!("note\t{}", inner.note),
            format!("guided\t{}", inner.settings.guided),
            format!("lang\t{}", if inner.settings.english() { "en" } else { "zh" }),
        ];
        for (i, (_, name)) in ACTIONS.iter().enumerate() {
            let error = inner.errors[i].as_deref().unwrap_or("");
            rows.push(format!("key\t{name}\t{}\t{error}", inner.settings.text(i)));
        }
        rows.join("\n")
    }
    /// Same line-delimited style as Panel::request.
    pub fn request(&self, message: &str) -> Result<String, String> {
        match message.split('\n').collect::<Vec<_>>().as_slice() {
            ["get"] => {}
            ["key", name, combo] => self.set_key(name, combo)?,
            // While a new combination is being typed, the old ones must not fire.
            ["pause"] => {
                let mut inner = self.inner.lock().unwrap();
                inner.paused = true;
                self.keys.apply([None, None, None]);
            }
            ["resume"] => {
                let mut inner = self.inner.lock().unwrap();
                if std::mem::take(&mut inner.paused) {
                    self.register(&mut inner);
                }
            }
            ["close", mode] => {
                let close = match *mode {
                    "tray" => Close::Tray,
                    "quit" => Close::Quit,
                    _ => return Err("無效設定".into()),
                };
                let mut inner = self.inner.lock().unwrap();
                let next = Settings { close, ..inner.settings.clone() };
                self.save(&next)?;
                inner.settings = next;
            }
            ["lang", language @ ("zh" | "en")] => {
                let mut inner = self.inner.lock().unwrap();
                let next = Settings { language: language.to_string(), ..inner.settings.clone() };
                self.save(&next)?;
                inner.settings = next;
            }
            ["guided"] => {
                let mut inner = self.inner.lock().unwrap();
                let next = Settings { guided: true, ..inner.settings.clone() };
                self.save(&next)?;
                inner.settings = next;
            }
            _ => return Err("無效指令".into()),
        }
        Ok(self.describe())
    }
}

/// Held for the life of the process. A second start wakes the first one and exits.
pub struct Instance {
    show: HANDLE,
    quit: HANDLE,
}
/// VIRYUNE_INSTANCE keeps automated tests apart from a copy the user is running.
fn event_name(kind: &str) -> HSTRING {
    let scope = std::env::var("VIRYUNE_INSTANCE").unwrap_or_default();
    format!("Local\\Viryune.Studio{scope}.{kind}").into()
}
unsafe impl Send for Instance {}
impl Instance {
    pub fn acquire() -> Option<Self> {
        unsafe {
            let show = CreateEventW(None, false, false, &event_name("Show")).ok()?;
            if GetLastError() == ERROR_ALREADY_EXISTS {
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                let _ = SetEvent(show);
                let _ = CloseHandle(show);
                return None;
            }
            let quit = CreateEventW(None, false, false, &event_name("Quit")).ok()?;
            Some(Self { show, quit })
        }
    }
    pub fn listen(self, show: impl Fn() + Send + 'static, quit: impl Fn() + Send + 'static) {
        thread::spawn(move || {
            let this = self;
            loop {
                match unsafe { WaitForMultipleObjects(&[this.show, this.quit], false, INFINITE) } {
                    WAIT_OBJECT_0 => show(),
                    e if e.0 == WAIT_OBJECT_0.0 + 1 => quit(),
                    _ => return,
                }
            }
        });
    }
}

/// Used by the installer. Asks a running copy to quit normally and waits for it, then
/// restores any device that an earlier crash left muted. Returns false on timeout.
pub fn shut_down_running_copy() -> bool {
    let name = event_name("Quit");
    let open = || unsafe { OpenEventW(EVENT_MODIFY_STATE, false, &name) };
    let mut gone = false;
    if let Ok(event) = open() {
        unsafe {
            let _ = SetEvent(event);
            let _ = CloseHandle(event);
        }
    }
    for _ in 0..100 {
        // The event disappears together with the process that owns it.
        match open() {
            Ok(event) => unsafe {
                let _ = CloseHandle(event);
            },
            Err(_) => {
                gone = true;
                break;
            }
        }
        thread::sleep(Duration::from_millis(100));
    }
    let _ = crate::audio::routes();
    gone
}
pub fn open_file(path: &std::path::Path) -> Result<(), String> {
    if !path.is_file() {
        return Err("找不到使用手冊檔案".into());
    }
    let file = HSTRING::from(path);
    let result = unsafe { ShellExecuteW(None, w!("open"), &file, None, None, SW_SHOWNORMAL) };
    // ShellExecute reports success as any value above 32.
    if result.0 as isize > 32 { Ok(()) } else { Err("無法開啟使用手冊".into()) }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn location() -> PathBuf {
        std::env::temp_dir().join(format!("viryune-desktop-{:?}", GUID::new().unwrap())).join("settings.toml")
    }
    #[test]
    fn combinations_need_a_modifier_and_one_key() {
        assert_eq!(parse("").unwrap(), None);
        assert_eq!(parse("Ctrl+Alt+F9").unwrap(), Some(Combo { mods: 3, key: 0x78 }));
        assert_eq!(parse("Win+Shift+K").unwrap(), Some(Combo { mods: 12, key: 0x4B }));
        assert!(parse("F13").unwrap().is_some());
        for bad in ["F9", "Shift+A", "Ctrl", "Ctrl+A+B", "Ctrl+F12", "Ctrl+F25", "Ctrl+Space", "Ctrl+"] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
    // Rare keys only, so the test does not disturb real shortcuts.
    #[test]
    fn hotkeys_fire_report_conflicts_and_are_released() {
        let file = location();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "toggle='Ctrl+Alt+Shift+F20'\nmute=''\nhide=''").unwrap();
        let (tx, rx) = mpsc::channel();
        let a = Desktop::open(Some(file.clone()), move |x| tx.send(x).unwrap());
        assert!(a.request("get").unwrap().contains("key\ttoggle\tCtrl+Alt+Shift+F20\t\n"));
        assert_eq!(a.close(), Close::Ask);
        let fire = |i| unsafe { PostThreadMessageW(a.keys.thread, WM_HOTKEY, WPARAM(i), LPARAM(0)).unwrap() };
        fire(1);
        assert_eq!(rx.recv_timeout(Duration::from_secs(2)).unwrap(), Action::Mute);

        // Another program (here a second copy) already owns the combination.
        let b = Desktop::open(Some(location()), |_| {});
        for name in ["toggle", "mute", "hide"] {
            b.request(&format!("key\n{name}\n")).unwrap();
        }
        let taken = b.request("key\nmute\nCtrl+Alt+Shift+F20").unwrap_err();
        assert_eq!(taken, "已被其他程式使用");
        assert!(b.request("get").unwrap().contains("key\tmute\t\t"), "old value kept");
        assert!(a.request("key\nhide\nCtrl+Alt+Shift+F20").is_err(), "duplicate inside Viryune");

        a.request("pause").unwrap();
        b.request("key\nmute\nCtrl+Alt+Shift+F20").unwrap();
        let conflict = a.request("resume").unwrap();
        assert!(conflict.contains("Ctrl+Alt+Shift+F20\t已被其他程式使用"));
        drop(b);
        a.request("pause").unwrap();
        assert!(!a.request("resume").unwrap().contains("已被"));

        assert!(a.request("get").unwrap().contains("guided\tfalse"));
        a.request("guided").unwrap();
        assert!(a.request("lang\nzh").unwrap().contains("lang\tzh"));
        assert!(a.request("lang\nen").unwrap().contains("lang\ten"));
        assert!(a.request("lang\nxx").is_err());
        a.request("close\ntray").unwrap();
        a.request("key\nhide\nCtrl+Alt+Shift+F21").unwrap();
        drop(a);
        let again = Desktop::open(Some(file.clone()), |_| {});
        assert_eq!(again.close(), Close::Tray);
        assert!(again.english(), "language kept");
        assert!(again.request("get").unwrap().contains("guided\ttrue"));
        assert!(again.request("get").unwrap().contains("key\thide\tCtrl+Alt+Shift+F21\t"));
        drop(again);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
    #[test]
    fn damaged_settings_fall_back_to_defaults() {
        let file = location();
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, "[oops").unwrap();
        let d = Desktop::open(Some(file.clone()), |_| {});
        assert!(d.request("get").unwrap().contains("note\t桌面設定檔損毀"));
        drop(d);
        fs::remove_dir_all(file.parent().unwrap()).unwrap();
    }
}
