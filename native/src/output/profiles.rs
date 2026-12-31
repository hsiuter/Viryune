use super::{filter::Chroma, Layout, H, W};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    io::{self, Write},
    path::{Path, PathBuf},
    sync::{mpsc, Arc, Mutex},
    time::Duration,
};
use windows::{
    core::{GUID, PWSTR},
    Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32,
            PROCESS_QUERY_LIMITED_INFORMATION,
        },
    },
};

pub(super) fn identity(pid: u32) -> Option<String> {
    if pid == 0 {
        return Some("avatar".into());
    }
    unsafe {
        let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut text = vec![0u16; 32768];
        let mut n = text.len() as u32;
        let result =
            QueryFullProcessImageNameW(h, PROCESS_NAME_WIN32, PWSTR(text.as_mut_ptr()), &mut n);
        let _ = CloseHandle(h);
        result.ok()?;
        let path = String::from_utf16(&text[..n as usize]).ok()?;
        (!path.is_empty()).then(|| path.to_lowercase())
    }
}
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Profile {
    #[serde(default)]
    pub mode: super::Mode,
    pub sender: String,
    pub endpoint: String,
    pub gain: u32,
    x: f32,
    y: f32,
    scale: f32,
    mirror: bool,
    flip: bool,
    hidden: bool,
    #[serde(default)]
    pub muted: bool,
    #[serde(default = "follow")]
    pub follow: bool,
    /// Empty, or the "#rrggbb" color to remove from the avatar picture.
    #[serde(default)]
    key: String,
    #[serde(default = "strength")]
    strength: u32,
}
fn follow() -> bool {
    true
}
fn strength() -> u32 {
    Chroma::default().strength
}
impl Default for Profile {
    fn default() -> Self {
        let l = Layout::default();
        Self {
            mode: Default::default(),
            sender: String::new(),
            endpoint: "off".into(),
            gain: 80,
            x: l.x / W as f32,
            y: l.y / H as f32,
            scale: l.scale,
            mirror: false,
            flip: false,
            hidden: false,
            muted: false,
            follow: l.follow,
            key: l.chroma.text(),
            strength: l.chroma.strength,
        }
    }
}
impl Profile {
    pub fn layout(&self) -> Layout {
        Layout {
            x: self.x * W as f32,
            y: self.y * H as f32,
            scale: self.scale,
            mirror: self.mirror,
            flip: self.flip,
            hidden: self.hidden,
            chroma: Chroma::parse(&self.key, self.strength).unwrap_or_default(),
            follow: self.follow,
        }
    }
    pub fn adjust(&mut self, chroma: &Chroma, follow: bool) {
        self.key = chroma.text();
        self.strength = chroma.strength;
        self.follow = follow;
    }
    pub fn capture(&mut self, l: &Layout, gain: u32, muted: bool) {
        self.x = l.x / W as f32;
        self.y = l.y / H as f32;
        self.scale = l.scale;
        self.mirror = l.mirror;
        self.flip = l.flip;
        self.hidden = l.hidden;
        self.gain = gain;
        self.muted = muted;
        self.adjust(&l.chroma, l.follow);
    }
    pub fn fields(&self) -> String {
        let l = self.layout();
        format!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}\t{}",
            self.sender,
            self.endpoint,
            self.gain,
            l.x.round(),
            l.y.round(),
            (l.scale * 100.).round(),
            self.mirror,
            self.flip,
            self.hidden,
            self.muted,
            self.mode.height,
            self.mode.fps,
            self.follow,
            self.key,
            self.strength
        )
    }
    fn valid(&self) -> bool {
        self.mode.valid()
            && Chroma::parse(&self.key, self.strength).is_ok()
            && self.gain <= 100
            && (-0.5..=1.5).contains(&self.x)
            && (-0.5..=1.5).contains(&self.y)
            && (0.05..=4.).contains(&self.scale)
            && !self.endpoint.is_empty()
            && !self.sender.contains(char::is_control)
            && !self.endpoint.contains(char::is_control)
    }
}
#[derive(Serialize, Deserialize, Clone)]
struct Data {
    version: u32,
    last: Option<String>,
    games: BTreeMap<String, Profile>,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            version: 1,
            last: None,
            games: BTreeMap::new(),
        }
    }
}
#[derive(Deserialize)]
struct Header {
    version: u32,
}
const FUTURE: &str = "設定檔版本較新";
fn decode(text: &str) -> Result<Data, String> {
    let header: Header = toml::from_str(text).map_err(|_| "設定檔格式損毀")?;
    if header.version > 1 {
        return Err(FUTURE.into());
    }
    let mut data: Data = toml::from_str(text).map_err(|_| "設定檔格式損毀")?;
    for p in data.games.values_mut() {
        if data.version == 0 {
            p.x /= 1280.;
            p.y /= 720.;
        }
        if !p.valid() {
            return Err("設定值超出範圍".into());
        }
    }
    data.version = 1;
    Ok(data)
}
fn write_file(path: &Path, data: &Data, expected: &mut Option<Vec<u8>>) -> io::Result<()> {
    let bytes = toml::to_string_pretty(data)
        .map_err(io::Error::other)?
        .into_bytes();
    fs::create_dir_all(path.parent().unwrap())?;
    let previous = match fs::read(path) {
        Ok(v) => Some(v),
        Err(e) if e.kind() == io::ErrorKind::NotFound => None,
        Err(e) => return Err(e),
    };
    if &previous != expected {
        return Err(io::Error::other("設定已由其他程式變更，請重新開啟面板"));
    }
    let tmp = path.with_extension(format!("{:?}.tmp", GUID::new().map_err(io::Error::other)?));
    let mut file = fs::File::create_new(&tmp)?;
    let result = (|| {
        file.write_all(&bytes)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&tmp, path)
    })();
    if result.is_err() {
        let _ = fs::remove_file(tmp);
    } else {
        *expected = Some(bytes);
    }
    result
}
enum Task {
    Save(Data),
    Flush(mpsc::Sender<()>),
}
struct Inner {
    data: Mutex<Data>,
    tx: mpsc::Sender<Task>,
    note: Arc<Mutex<String>>,
}
#[derive(Clone)]
pub(super) struct Store(Arc<Inner>);
impl Default for Store {
    fn default() -> Self {
        #[cfg(test)]
        let root =
            Some(std::env::temp_dir().join(format!("viryune-test-{:?}", GUID::new().unwrap())));
        #[cfg(not(test))]
        let root = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
        Self::open(root.map(|d| d.join("Viryune").join("profiles.toml")))
    }
}
impl Store {
    pub fn open(path: Option<PathBuf>) -> Self {
        let mut data = Data::default();
        let mut original = None;
        let mut notice = String::new();
        let mut writable = path.is_some();
        if let Some(file) = &path {
            match fs::read(file) {
                Ok(bytes) => {
                    match std::str::from_utf8(&bytes)
                        .map_err(|_| "無法讀取設定編碼".to_owned())
                        .and_then(decode)
                    {
                        Ok(value) => data = value,
                        Err(reason) => {
                            let backup = file.with_extension(format!(
                                "invalid-{:?}.toml",
                                GUID::new().unwrap_or_default()
                            ));
                            writable = reason != FUTURE && fs::copy(file, backup).is_ok();
                            notice = if writable {
                                format!("{reason}，原檔已備份，暫用預設值")
                            } else {
                                format!("{reason}，原檔保留，本次不寫入")
                            }
                        }
                    }
                    original = Some(bytes)
                }
                Err(e) if e.kind() == io::ErrorKind::NotFound => {}
                Err(e) => {
                    notice = format!("無法載入設定，本次不寫入：{e}");
                    writable = false
                }
            }
        } else {
            notice = "找不到使用者資料目錄，本次不寫入".into()
        }
        let (tx, rx) = mpsc::channel();
        let note = Arc::new(Mutex::new(notice));
        let warning = note.clone();
        std::thread::spawn(move || {
            let mut pending = None;
            loop {
                let event = if pending.is_some() {
                    rx.recv_timeout(Duration::from_millis(350))
                } else {
                    rx.recv().map_err(|_| mpsc::RecvTimeoutError::Disconnected)
                };
                let disconnected = matches!(event, Err(mpsc::RecvTimeoutError::Disconnected));
                let ack = match event {
                    Ok(Task::Save(value)) => {
                        pending = Some(value);
                        continue;
                    }
                    Ok(Task::Flush(done)) => Some(done),
                    _ => None,
                };
                if let Some(value) = pending.take().filter(|_| writable) {
                    if let Err(e) = write_file(path.as_ref().unwrap(), &value, &mut original) {
                        *warning.lock().unwrap() = format!("無法儲存遊戲設定：{e}")
                    }
                }
                if let Some(done) = ack {
                    let _ = done.send(());
                }
                if disconnected {
                    break;
                }
            }
        });
        Self(Arc::new(Inner {
            data: Mutex::new(data),
            tx,
            note,
        }))
    }
    pub fn note(&self) -> String {
        self.0.note.lock().unwrap().clone()
    }
    pub fn last(&self) -> Option<String> {
        self.0.data.lock().unwrap().last.clone()
    }
    pub fn get(&self, id: &str) -> Option<Profile> {
        self.0.data.lock().unwrap().games.get(id).cloned()
    }
    pub fn set(&self, id: &str, p: Option<Profile>) {
        let mut d = self.0.data.lock().unwrap();
        if let Some(p) = p {
            if !p.valid() || (d.last.as_deref() == Some(id) && d.games.get(id) == Some(&p)) {
                return;
            }
            d.games.insert(id.into(), p);
            d.last = Some(id.to_owned());
        } else {
            d.games.remove(id);
            if d.last.as_deref() == Some(id) {
                d.last = None
            }
        }
        let _ = self.0.tx.send(Task::Save(d.clone()));
    }
    pub fn flush(&self) {
        let (tx, rx) = mpsc::channel();
        if self.0.tx.send(Task::Flush(tx)).is_ok() {
            let _ = rx.recv();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn location() -> PathBuf {
        std::env::temp_dir()
            .join(format!("viryune-test-{:?}", GUID::new().unwrap()))
            .join("profiles.toml")
    }
    #[test]
    fn independent_profiles_survive_restart() {
        let file = location();
        let store = Store::open(Some(file.clone()));
        let a = r"C:\Games\終末地\Endfield.exe";
        let b = r"C:\Games\VRChat.exe";
        assert_eq!(store.last(), None);
        let mut p = Profile {
            sender: "VTubeStudioSpout".into(),
            endpoint: "{device-1}".into(),
            ..Profile::default()
        };
        p.capture(
            &Layout {
                x: 960.,
                y: 540.,
                scale: 0.45,
                mirror: true,
                hidden: true,
                flip: true,
                chroma: Chroma::parse("#00ff00", 45).unwrap(),
                follow: false,
            },
            0,
            true,
        );
        store.set(a, Some(p.clone()));
        store.set(b, Some(Profile::default()));
        store.flush();
        assert_eq!(store.note(), "");
        let reloaded = Store::open(Some(file.clone()));
        assert_eq!(reloaded.last().as_deref(), Some(b));
        assert_eq!(reloaded.get(a), Some(p.clone()));
        assert_eq!(reloaded.get(b), Some(Profile::default()));
        reloaded.set(b, None);
        reloaded.flush();
        let final_state = Store::open(Some(file.clone()));
        assert!(final_state.get(b).is_none());
        assert_eq!(final_state.get(a), Some(p));
        fs::remove_file(file).unwrap()
    }
    #[test]
    fn migrate_pixel_positions_and_reject_invalid_numbers() {
        let mut data = Data {
            version: 0,
            ..Default::default()
        };
        let mut p = Profile {
            x: 640.,
            y: 180.,
            ..Profile::default()
        };
        data.games.insert("game".into(), p.clone());
        let updated = decode(&toml::to_string(&data).unwrap()).unwrap();
        assert_eq!(updated.version, 1);
        assert_eq!(updated.games["game"].x, 0.5);
        assert_eq!(updated.games["game"].y, 0.25);
        p.x = f32::NAN;
        assert!(!p.valid());
    }
    #[test]
    fn v05_keeps_orientation_and_defaults_to_720p30() {
        let old = r#"
version = 1
[games.game]
sender = "VTubeStudioSpout"
endpoint = "off"
gain = 0
x = 0.75
y = 0.25
scale = 0.5
mirror = false
flip = true
hidden = false
muted = true
"#;
        let data = decode(old).unwrap();
        let p = &data.games["game"];
        assert_eq!((p.mode.height, p.mode.fps), (720, 30));
        assert!(p.flip && p.muted);
        assert_eq!((p.layout().x, p.layout().y), (960., 180.));
    }
    #[test]
    fn corrupt_backup_and_future_version_protection() {
        let file = location();
        let dir = file.parent().unwrap();
        fs::create_dir_all(dir).unwrap();
        fs::write(&file, "[oops").unwrap();
        let store = Store::open(Some(file.clone()));
        assert!(!store.note().is_empty());
        store.set("avatar", Some(Profile::default()));
        store.flush();
        assert!(decode(&fs::read_to_string(&file).unwrap()).is_ok());
        let backup = fs::read_dir(dir)
            .unwrap()
            .flatten()
            .find(|f| f.path() != file)
            .unwrap()
            .path();
        assert_eq!(fs::read_to_string(&backup).unwrap(), "[oops");
        fs::write(&file, "version = 99").unwrap();
        let future = Store::open(Some(file.clone()));
        future.set("avatar", Some(Profile::default()));
        future.flush();
        assert_eq!(fs::read_to_string(&file).unwrap(), "version = 99");
        fs::remove_file(backup).unwrap();
        fs::remove_file(file).unwrap()
    }
    #[test]
    fn delayed_commit_keeps_latest_change() {
        let file = location();
        let store = Store::open(Some(file.clone()));
        for gain in 40..=80 {
            store.set(
                "game",
                Some(Profile {
                    gain,
                    ..Profile::default()
                }),
            )
        }
        for _ in 0..40 {
            if file.exists() {
                break;
            }
            std::thread::sleep(Duration::from_millis(50))
        }
        assert_eq!(
            Store::open(Some(file.clone())).get("game").unwrap().gain,
            80
        );
        fs::remove_file(file).unwrap()
    }
}
