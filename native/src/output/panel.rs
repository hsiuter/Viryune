//! Control path only. Video and PCM stay inside the native rendering thread.
use super::filter::Chroma;
use super::profiles::{identity, Profile, Store};
use super::*;
use std::sync::{
    mpsc::{self, Receiver, Sender},
    Arc, Mutex,
};
type Reply = std::result::Result<String, String>;
fn clean(s: &str) -> String {
    s.replace(char::is_control, " ")
}
fn windows_list() -> Result<Vec<(HWND, u32, String)>> {
    let mut rows: Vec<(HWND, u32, String)> = Vec::new();
    unsafe { EnumWindows(Some(list), LPARAM(std::ptr::addr_of_mut!(rows) as isize))? }
    Ok(rows)
}
fn target(key: &str) -> std::result::Result<(usize, u32), String> {
    if key == "avatar" {
        return Ok((0, 0));
    }
    windows_list()
        .map_err(|e| e.to_string())?
        .into_iter()
        .find(|(h, p, _)| format!("{}:{p}", h.0 as usize) == key)
        .map(|(h, p, _)| (h.0 as usize, p))
        .ok_or_else(|| "遊戲視窗已關閉，請重新整理".into())
}
fn restore(last: Option<String>, candidates: &[String]) -> String {
    match (last.as_deref(), candidates) {
        (None, _) => String::new(),
        (Some("avatar"), _) => "restore	avatar".into(),
        (_, [key]) => format!("restore	{key}"),
        (_, []) => "hint	上次的遊戲尚未開啟。開啟後可按「更新來源」。".into(),
        _ => "hint	上次的遊戲有多個視窗，請手動選擇。".into(),
    }
}
fn catalog(store: &Store) -> Result<String> {
    let mut rows = vec![];
    let last = store.last();
    let mut candidates = vec![];
    for (w, pid, title) in windows_list()? {
        if last.is_some() && identity(pid) == last {
            candidates.push(format!("{}:{pid}", w.0 as usize))
        }
        rows.push(format!("window\t{}:{pid}\t{}", w.0 as usize, clean(&title)));
    }
    rows.push(restore(last, &candidates));
    rows.push(format!("storage\t{}", clean(&store.note())));
    for name in spout::senders() {
        rows.push(format!("sender\t{}", clean(&name)))
    }
    match audio::routes() {
        Ok(routes) => {
            if let Some(r) = audio::quiet::pick(&routes) {
                rows.push(format!("auto\t{}", r.endpoint));
            }
            for r in routes {
                if let Some(lab) = &r.lab {
                    let (hz, channels) = lab.mix.unwrap_or_default();
                    rows.push(format!(
                        "audio-lab\t{}\t{hz}\t{channels}\t{}",
                        r.endpoint, lab.shared
                    ));
                }
                let condition = if r.unknown {
                    "unknown"
                } else if r.reason.is_some() {
                    "busy"
                } else {
                    "free"
                };
                rows.push(format!(
                    "device\t{}\t{}\t{}\t{}\t{}",
                    r.endpoint,
                    clean(&r.name),
                    condition,
                    r.reason.unwrap_or("閒置"),
                    if r.kind.muted() { "mute" } else { "plain" }
                ));
            }
        }
        Err(e) => rows.push(format!("warning\t{}", clean(&e.to_string()))),
    }
    Ok(rows.join("\n"))
}
enum Action {
    Stop,
    Key(usize),
    Gain(u32),
    Scale(f32),
    Move(f32, f32),
    Position(f32, f32),
    Adjust(Chroma, bool),
}
pub(super) struct Link {
    id: Option<String>,
    store: Store,
    initial: Profile,
    selection: [String; 3],
    rx: Receiver<Action>,
    status: Arc<Mutex<String>>,
}
impl Link {
    pub(super) fn layout(&self) -> Layout {
        self.initial.layout()
    }
    pub(super) fn remember(&self, l: &Layout, s: &Sound) {
        if let Some(id) = &self.id {
            let mut p = self.initial.clone();
            p.capture(l, s.gain, s.muted);
            self.store.set(id, Some(p));
        }
    }
    pub(super) fn apply(&self, l: &mut Layout, s: &mut Sound) -> bool {
        loop {
            match self.rx.try_recv() {
                Ok(Action::Stop) | Err(mpsc::TryRecvError::Disconnected) => return false,
                Err(mpsc::TryRecvError::Empty) => return true,
                Ok(Action::Key(k)) => match k {
                    77 => l.mirror = !l.mirror,
                    70 => l.flip = !l.flip,
                    72 => l.hidden = !l.hidden,
                    82 => {
                        *l = Layout {
                            chroma: l.chroma,
                            follow: l.follow,
                            ..Default::default()
                        }
                    }
                    65 => s.key(k),
                    _ => {}
                },
                Ok(Action::Gain(v)) => {
                    s.gain = v;
                    if let Some(session) = &s.session {
                        session.set_gain(s.effective())
                    }
                }
                Ok(Action::Adjust(chroma, follow)) => {
                    l.chroma = chroma;
                    l.follow = follow
                }
                Ok(Action::Scale(v)) => l.scale = v,
                Ok(Action::Position(x, y)) => {
                    l.x = x;
                    l.y = y
                }
                Ok(Action::Move(dx, dy)) => {
                    l.x = (l.x + dx).clamp(-640., 1920.);
                    l.y = (l.y + dy).clamp(-360., 1080.)
                }
            }
        }
    }
    #[allow(clippy::too_many_arguments)]
    pub(super) fn report(
        &self,
        l: &Layout,
        s: &Sound,
        avatar: bool,
        ready: bool,
        rate: f32,
        title: &str,
        pictured: bool,
    ) {
        let (input, output, probe, drop) = s.meter;
        let fields = [
            if ready { "live" } else { "starting" }.to_owned(),
            avatar.to_string(),
            l.hidden.to_string(),
            l.mirror.to_string(),
            l.flip.to_string(),
            (100. * l.scale).round().to_string(),
            s.gain.to_string(),
            s.muted.to_string(),
            input.to_string(),
            output.to_string(),
            probe.to_string(),
            drop.to_string(),
            s.ready.to_string(),
            clean(&s.fault),
            l.x.round().to_string(),
            l.y.round().to_string(),
            self.selection[0].clone(),
            self.selection[1].clone(),
            self.selection[2].clone(),
            s.relay.to_string(),
            clean(&self.store.note()),
            self.initial.mode.height.to_string(),
            self.initial.mode.fps.to_string(),
            format!("{rate:.1}"),
            l.follow.to_string(),
            l.chroma.text(),
            l.chroma.strength.to_string(),
            // Empty while waiting for the game to come back.
            clean(title),
            pictured.to_string(),
        ];
        *self.status.lock().unwrap() = fields.join("\t")
    }
}
/// Summary for the tray.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub active: bool,
    /// Game audio is being relayed, so muting has an effect.
    pub relay: bool,
    pub muted: bool,
}
fn summary(status: &str) -> State {
    let fields: Vec<_> = status.split('\t').collect();
    let flag = |i: usize| fields.get(i) == Some(&"true");
    let active = !matches!(fields[0], "" | "idle");
    State {
        active,
        relay: active && flag(19),
        muted: active && flag(7),
    }
}
#[derive(Default)]
pub struct Panel {
    store: Store,
    tx: Mutex<Option<Sender<Action>>>,
    status: Arc<Mutex<String>>,
}
impl Panel {
    fn send(&self, action: Action) -> Reply {
        self.tx
            .lock()
            .unwrap()
            .as_ref()
            .ok_or("未啟動輸出")?
            .send(action)
            .map_err(|_| "輸出已停止")?;
        Ok(String::new())
    }
    fn start(
        &self,
        key: &str,
        sender: &str,
        endpoint: &str,
        gain: u32,
        confirmed: bool,
        mode: Option<Mode>,
    ) -> Reply {
        let mut slot = self.tx.lock().unwrap();
        if slot.is_some() && !self.status.lock().unwrap().starts_with("idle") {
            return Err("已有輸出視窗".into());
        }
        let (handle, pid) = target(key)?;
        if key == "avatar" && (sender.is_empty() || endpoint != "off") {
            return Err("角色預覽需要 Spout2，且不得啟用音訊".into());
        }
        let id = identity(pid);
        let mut initial = id
            .as_ref()
            .and_then(|key| self.store.get(key))
            .unwrap_or_default();
        initial.sender = sender.into();
        initial.endpoint = endpoint.into();
        initial.gain = gain;
        if let Some(m) = mode {
            initial.mode = m
        }
        let mode = initial.mode;
        let muted = initial.muted;
        let mut dest = endpoint.to_owned();
        if !matches!(endpoint, "off" | "meter") {
            let routes = audio::routes().map_err(|e| e.to_string())?;
            let route = if endpoint == "auto" {
                audio::quiet::pick(&routes).ok_or("沒有閒置的內建音效或螢幕音訊，請手動選擇裝置")?
            } else {
                routes
                    .iter()
                    .find(|r| r.endpoint == endpoint)
                    .ok_or("找不到音訊裝置")?
            };
            dest = route.endpoint.clone();
            if route.reason.is_some() && !(route.unknown && confirmed) {
                return Err("裝置使用中或尚未確認路由".into());
            }
        }
        let (tx, rx) = mpsc::channel();
        let status = self.status.clone();
        *status.lock().unwrap() = "starting".into();
        let link = Link {
            id,
            initial,
            store: self.store.clone(),
            selection: [key.into(), sender.into(), endpoint.into()],
            rx,
            status: status.clone(),
        };
        let sender = sender.to_owned();
        let endpoint = dest;
        let store = self.store.clone();
        thread::Builder::new()
            .name("viryune-output".into())
            .spawn(move || {
                let outcome = std::panic::catch_unwind(|| unsafe {
                    RoInitialize(RO_INIT_MULTITHREADED)?;
                    let result = (|| {
                        let mut sound = Sound {
                            panel: true,
                            gain,
                            muted,
                            ..Default::default()
                        };
                        if endpoint != "off" {
                            let relay = endpoint != "meter";
                            let dest = if relay { endpoint } else { String::new() };
                            sound.plan = Some((dest.clone(), confirmed));
                            sound.session = Some(audio::Session::live(
                                pid,
                                dest,
                                sound.effective(),
                                confirmed,
                            )?);
                            sound.relay = relay;
                            if relay {
                                sound.probe = audio::Session::probe().ok()
                            }
                        }
                        render(
                            HWND(handle as _),
                            pid,
                            sender,
                            false,
                            sound,
                            Some(link),
                            mode,
                        )
                    })();
                    RoUninitialize();
                    result
                });
                store.flush();
                *status.lock().unwrap() = match outcome {
                    Ok(Ok(())) => "idle".into(),
                    Ok(Err(e)) => format!("idle\t{}", clean(&e.to_string())),
                    Err(_) => "idle\t輸出執行緒中斷".into(),
                };
            })
            .map_err(|e| {
                *self.status.lock().unwrap() = "idle".into();
                e.to_string()
            })?;
        *slot = Some(tx);
        Ok("starting".into())
    }
    pub fn request(&self, message: &str) -> Reply {
        let args: Vec<_> = message.split('\n').collect();
        let number = |s: &str| s.parse::<u32>().map_err(|_| "無效數值");
        match args.as_slice() {
            ["resources"] => resources::snapshot().map_err(|e| e.to_string()),
            ["audio-test" | "lab-test", endpoint, "acknowledged", confirmation] => {
                let _slot = self.tx.try_lock().map_err(|_| "正在處理其他操作")?;
                let status = self.status.lock().unwrap().clone();
                if !status.is_empty() && !status.starts_with("idle") {
                    return Err("請先停止輸出".into());
                }
                let route = audio::routes()
                    .map_err(|e| e.to_string())?
                    .into_iter()
                    .find(|r| r.endpoint == *endpoint)
                    .ok_or("找不到測試裝置")?;
                if args[0] == "lab-test" && route.lab.is_none() {
                    return Err("找不到 Viryune 測試裝置，請更新來源".into());
                }
                let confirmed = route.unknown && *confirmation == "yes";
                if route.reason.is_some() && !confirmed {
                    return Err("裝置使用中或尚未確認閒置".into());
                }
                audio::lab::test_route(route.endpoint, confirmed)
            }
            ["list"] => catalog(&self.store).map_err(|e| e.to_string()),
            ["profile", key] => {
                let Some(id) = identity(target(key)?.1) else {
                    return Ok("temporary".into());
                };
                Ok(self
                    .store
                    .get(&id)
                    .map(|p| format!("saved\t{}", p.fields()))
                    .unwrap_or_else(|| "new".into()))
            }
            ["reset", key] | ["save", key, _, _] | ["save", key, _, _, _, _] => {
                let _slot = self.tx.lock().unwrap();
                let status = self.status.lock().unwrap();
                if !status.is_empty() && !status.starts_with("idle") {
                    return Err("請先停止輸出".into());
                }
                let id = identity(target(key)?.1).ok_or("無法讀取遊戲路徑，僅限本次使用")?;
                if args[0] == "reset" {
                    self.store.set(&id, None)
                } else {
                    let mut p = self.store.get(&id).unwrap_or_default();
                    if args.len() == 6 {
                        p.mode = Mode::parse(args[4], args[5])?
                    }
                    p.sender = args[2].into();
                    p.endpoint = if *key == "avatar" { "off" } else { args[3] }.into();
                    self.store.set(&id, Some(p));
                }
                self.store.flush();
                Ok(self.store.note())
            }
            ["status"] => {
                let value = self.status.lock().unwrap();
                Ok(if value.is_empty() {
                    "idle".into()
                } else {
                    value.clone()
                })
            }
            ["start", key, sender, endpoint, gain, confirmed]
            | ["start", key, sender, endpoint, gain, confirmed, _, _] => self.start(
                key,
                sender,
                endpoint,
                number(gain)?.min(100),
                *confirmed == "yes",
                if args.len() == 8 {
                    Some(Mode::parse(args[6], args[7])?)
                } else {
                    None
                },
            ),
            ["adjust", key, color, strength, follow] => {
                let chroma = Chroma::parse(color, number(strength)?)?;
                let follow = *follow == "yes";
                if self.state().active {
                    return self.send(Action::Adjust(chroma, follow));
                }
                let id = identity(target(key)?.1).ok_or("無法讀取遊戲路徑，僅限本次使用")?;
                let mut p = self.store.get(&id).unwrap_or_default();
                p.adjust(&chroma, follow);
                self.store.set(&id, Some(p));
                Ok(self.store.note())
            }
            ["stop"] => self.send(Action::Stop),
            ["gain", v] => self.send(Action::Gain(number(v)?.min(100))),
            ["scale", v] => self.send(Action::Scale(number(v)?.clamp(5, 400) as f32 / 100.)),
            ["key", k] => self.send(Action::Key(match *k {
                "mirror" => 77,
                "flip" => 70,
                "hide" => 72,
                "reset" => 82,
                "mute" => 65,
                _ => return Err("無效操作".into()),
            })),
            ["position", x, y] => self.send(Action::Position(
                number(x)?.min(W) as f32,
                number(y)?.min(H) as f32,
            )),
            ["move", dir] => {
                let (x, y) = match *dir {
                    "up" => (0., -20.),
                    "down" => (0., 20.),
                    "left" => (-20., 0.),
                    "right" => (20., 0.),
                    _ => return Err("無效方向".into()),
                };
                self.send(Action::Move(x, y))
            }
            _ => Err("無效指令".into()),
        }
    }
}
impl Panel {
    pub fn state(&self) -> State {
        summary(&self.status.lock().unwrap())
    }
    pub fn shutdown(&self) {
        let _ = self.send(Action::Stop);
        // Long enough for the audio thread to restore a muted device.
        for _ in 0..300 {
            let state = self.status.lock().unwrap().clone();
            if state.is_empty() || state.starts_with("idle") {
                break;
            }
            thread::sleep(Duration::from_millis(10))
        }
        self.store.flush();
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        self.shutdown()
    }
}
#[test]
fn tray_summary() {
    assert_eq!(summary(""), State::default());
    assert_eq!(summary("idle\t錯誤"), State::default());
    assert!(summary("starting").active);
    let mut row = vec!["live"; 24];
    row[7] = "true";
    row[19] = "true";
    let s = summary(&row.join("\t"));
    assert!(s.active && s.relay && s.muted);
}
#[test]
fn last_window_selection() {
    assert_eq!(
        restore(Some("game".into()), &["700:930".into()]),
        "restore\t700:930"
    );
    assert!(restore(Some("game".into()), &[]).starts_with("hint"));
    assert!(restore(Some("game".into()), &["31:40".into(), "40:50".into()]).starts_with("hint"));
    assert!(restore(None, &[]).is_empty());
}
#[test]
fn panel_reopens_profile_on_disk() {
    let path = std::env::temp_dir().join(format!("viryune-panel-{:?}.toml", GUID::new().unwrap()));
    let open = || Panel {
        store: Store::open(Some(path.clone())),
        tx: Mutex::default(),
        status: Arc::default(),
    };
    {
        let p = open();
        assert!(p.request("save\navatar\nMySpout\noff\n2160\n60").is_err());
        assert!(p
            .request("start\navatar\nMySpout\noff\n80\nno\n1080\n90")
            .is_err());
        assert_eq!(
            p.request("save\navatar\nMySpout\noff\n1080\n60").unwrap(),
            ""
        );
        p.request("start\navatar\nMySpout\noff\n80\nno").unwrap();
        p.request("key\nflip").unwrap();
        p.request("position\n960\n540").unwrap();
        p.request("scale\n45").unwrap();
    }
    let p = open();
    assert!(p.request("list").unwrap().contains("restore\tavatar"));
    assert_eq!(
        p.request("profile\navatar").unwrap(),
        "saved\tMySpout\toff\t80\t960\t540\t45\tfalse\ttrue\tfalse\tfalse\t1080\t60\ttrue\t\t30"
    );
    p.request("start\navatar\nMySpout\noff\n80\nno").unwrap();
    for _ in 0..100 {
        if p.request("status").unwrap().starts_with("live") {
            break;
        }
        thread::sleep(Duration::from_millis(30));
    }
    let status = p.request("status").unwrap();
    assert!(status.starts_with("live\tfalse\tfalse\tfalse\ttrue\t45"));
    assert!(status.contains("\t960\t540\tavatar\tMySpout"));
    assert!(status.contains("\t1080\t60\t"));
    for _ in 0..100 {
        if p.request("status")
            .unwrap()
            .split('\t')
            .nth(23)
            .and_then(|s| s.parse::<f32>().ok())
            .is_some_and(|rate| rate > 0.)
        {
            drop(p);
            std::fs::remove_file(path).unwrap();
            return;
        }
        thread::sleep(Duration::from_millis(30));
    }
    panic!("no local presentation rate reported");
}
#[test]
fn panel_lifecycle() {
    let p = Panel::default();
    assert!(p.request("audio-test\noff\nacknowledged\nno").is_err());
    assert!(p.request("audio-test\noff").is_err());
    assert_eq!(p.request("profile\navatar").unwrap(), "new");
    assert!(p.request("start\navatar\n\noff\n80\nno").is_err());
    assert!(p
        .request("start\navatar\ntest\noff\n80\nno\n1440\n60")
        .is_ok());
    for _ in 0..100 {
        if p.request("status").unwrap().starts_with("live") {
            break;
        }
        thread::sleep(Duration::from_millis(30));
    }
    assert!(p.request("status").unwrap().starts_with("live"));
    assert_eq!(
        p.request("audio-test\noff\nacknowledged\nno").unwrap_err(),
        "請先停止輸出"
    );
    p.request("key\nmirror").unwrap();
    p.request("scale\n75").unwrap();
    thread::sleep(Duration::from_millis(200));
    assert!(p
        .request("status")
        .unwrap()
        .starts_with("live\tfalse\tfalse\ttrue\tfalse\t75"));
    assert!(p.request("reset\navatar").is_err());
    assert!(p.request("adjust\navatar\ngreen\n55\nno").is_err());
    p.request("adjust\navatar\n#00ff00\n55\nno").unwrap();
    p.request("position\n555\n333").unwrap();
    p.request("stop").unwrap();
    for _ in 0..100 {
        if p.request("status").unwrap() == "idle" {
            assert_eq!(
                p.request("profile\navatar").unwrap(),
                "saved\ttest\toff\t80\t555\t333\t75\ttrue\tfalse\tfalse\tfalse\t1440\t60\tfalse\t#00ff00\t55"
            );
            p.request("reset\navatar").unwrap();
            assert_eq!(p.request("profile\navatar").unwrap(), "new");
            return;
        }
        thread::sleep(Duration::from_millis(20))
    }
    panic!("stop failed")
}
