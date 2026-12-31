//! Finds the window to show when a launcher opens the real game, or a match ends.
//! Another window may only take over if it belongs to the same installation.
use super::{list, profiles::identity};
use std::time::{Duration, Instant};
use windows::Win32::{
    Foundation::{CloseHandle, FILETIME, HWND, LPARAM, RECT},
    Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED},
    System::Threading::{GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION},
    UI::WindowsAndMessaging::*,
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Candidate {
    pub hwnd: usize,
    pub pid: u32,
    pub title: String,
    path: String,
    started: u64,
    area: i64,
    /// Large enough and on screen. Hidden, minimized or small windows never take over.
    usable: bool,
}
struct Anchor {
    path: String,
    title: String,
    folder: Option<String>,
}
/// The installation folder of a program, or nothing for places that hold unrelated programs.
fn folder(path: &str) -> Option<String> {
    let dir = path.rsplit_once('\\')?.0;
    let parts: Vec<_> = dir.split('\\').collect();
    let shared = match parts.as_slice() {
        [] | [_] | ["", ..] | [_, "windows", ..] => true,
        [_, "program files" | "program files (x86)" | "programdata" | "users"] => true,
        [_, "users", _] => true,
        [_, "users", .., "desktop" | "downloads" | "documents"] => true,
        _ => false,
    };
    (!shared).then(|| format!("{dir}\\"))
}
impl Anchor {
    fn new(path: String, title: String) -> Self {
        Self {
            folder: folder(&path),
            path,
            title,
        }
    }
    /// Another program from the same installation, such as the match window of a launcher.
    fn game(&self, c: &Candidate) -> bool {
        c.path != self.path
            && self
                .folder
                .as_ref()
                .is_some_and(|f| c.path.starts_with(f.as_str()))
    }
    /// The chosen window again. The title has to match, so that closing one browser window
    /// never shows another one.
    fn again(&self, c: &Candidate) -> bool {
        c.path == self.path && c.title == self.title
    }
    fn pick<'a>(&self, current: Option<usize>, rows: &'a [Candidate]) -> Option<&'a Candidate> {
        if let Some(hwnd) = current {
            let shown = rows.iter().find(|c| c.hwnd == hwnd);
            // Only the launcher gives way while it is still open.
            if shown.is_some_and(|c| self.game(c)) {
                return None;
            }
        }
        rows.iter()
            .filter(|c| c.usable && Some(c.hwnd) != current)
            .filter(|c| self.game(c) || (current.is_none() && self.again(c)))
            .max_by_key(|c| (self.game(c), c.started, c.area))
    }
}
fn started(pid: u32) -> u64 {
    unsafe {
        let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return 0;
        };
        let (mut start, mut a, mut b, mut c) = <[FILETIME; 4]>::default().into();
        let result = GetProcessTimes(h, &mut start, &mut a, &mut b, &mut c);
        let _ = CloseHandle(h);
        if result.is_err() {
            return 0;
        }
        (start.dwHighDateTime as u64) << 32 | start.dwLowDateTime as u64
    }
}
unsafe fn usable(h: HWND) -> (bool, i64) {
    let mut client = RECT::default();
    let _ = GetClientRect(h, &mut client);
    let mut cloaked = 0u32;
    let _ = DwmGetWindowAttribute(h, DWMWA_CLOAKED, std::ptr::addr_of_mut!(cloaked).cast(), 4);
    let tool = GetWindowLongPtrW(h, GWL_EXSTYLE) as u32 & WS_EX_TOOLWINDOW.0 != 0;
    let owned = GetWindow(h, GW_OWNER).is_ok_and(|o| !o.is_invalid());
    let fits = client.right >= 480 && client.bottom >= 270;
    (
        fits && cloaked == 0 && !tool && !owned && !IsIconic(h).as_bool(),
        client.right as i64 * client.bottom as i64,
    )
}
fn scan() -> Vec<Candidate> {
    let mut rows: Vec<(HWND, u32, String)> = Vec::new();
    unsafe {
        let _ = EnumWindows(Some(list), LPARAM(std::ptr::addr_of_mut!(rows) as isize));
        rows.into_iter()
            .filter_map(|(h, pid, title)| {
                let path = identity(pid)?;
                let (usable, area) = usable(h);
                Some(Candidate {
                    hwnd: h.0 as usize,
                    pid,
                    title,
                    path,
                    started: started(pid),
                    area,
                    usable,
                })
            })
            .collect()
    }
}
const EVERY: Duration = Duration::from_millis(700);
pub(super) enum Step {
    Stay,
    /// The shown window is hidden, and nothing can replace it yet.
    Lost,
    Switch(Candidate),
}
pub(super) struct Follower {
    anchor: Option<Anchor>,
    next: Instant,
    seen: Option<usize>,
    hidden: u32,
}
impl Follower {
    pub fn new(pid: u32, title: &str) -> Self {
        Self {
            anchor: identity(pid)
                .filter(|_| pid != 0)
                .map(|path| Anchor::new(path, title.to_owned())),
            next: Instant::now(),
            seen: None,
            hidden: 0,
        }
    }
    /// False when Windows does not reveal the program path. The output then ends with the window.
    pub fn able(&self) -> bool {
        self.anchor.is_some()
    }
    pub fn step(&mut self, current: Option<usize>) -> Step {
        let Some(anchor) = &self.anchor else {
            return Step::Stay;
        };
        if Instant::now() < self.next {
            return Step::Stay;
        }
        self.next = Instant::now() + EVERY;
        let rows = scan();
        // Two scans in a row skip splash screens and windows that are still opening.
        let found = anchor.pick(current, &rows).cloned();
        let before = std::mem::replace(&mut self.seen, found.as_ref().map(|c| c.hwnd));
        if let Some(c) = found {
            if before == Some(c.hwnd) {
                self.seen = None;
                self.hidden = 0;
                return Step::Switch(c);
            }
            return Step::Stay;
        }
        self.hidden = match current {
            Some(h) if !rows.iter().any(|c| c.hwnd == h) => self.hidden + 1,
            _ => 0,
        };
        if self.hidden >= 3 {
            self.hidden = 0;
            return Step::Lost;
        }
        Step::Stay
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    const CLIENT: &str = r"c:\riot games\league of legends\leagueclientux.exe";
    const MATCH: &str = r"c:\riot games\league of legends\game\league of legends.exe";
    fn row(hwnd: usize, path: &str, title: &str, started: u64) -> Candidate {
        Candidate {
            hwnd,
            pid: hwnd as u32,
            title: title.into(),
            path: path.into(),
            started,
            area: 1280 * 720,
            usable: true,
        }
    }
    fn hwnd(found: Option<&Candidate>) -> Option<usize> {
        found.map(|c| c.hwnd)
    }
    #[test]
    fn launcher_to_match_and_back() {
        let a = Anchor::new(CLIENT.into(), "League of Legends".into());
        let client = row(1, CLIENT, "League of Legends", 10);
        let game = row(2, MATCH, "League of Legends (TM) Client", 20);
        let chat = row(
            3,
            r"c:\users\me\appdata\local\discord\discord.exe",
            "Discord",
            30,
        );
        assert_eq!(hwnd(a.pick(Some(1), &[client.clone(), chat.clone()])), None);
        let both = [client.clone(), game.clone(), chat.clone()];
        assert_eq!(hwnd(a.pick(Some(1), &both)), Some(2));
        assert_eq!(
            hwnd(a.pick(Some(2), &both)),
            None,
            "the launcher must not take over"
        );
        assert_eq!(hwnd(a.pick(None, &[client.clone(), chat.clone()])), Some(1));
        let hidden = Candidate {
            usable: false,
            ..client
        };
        assert_eq!(hwnd(a.pick(None, &[hidden, chat])), None);
    }
    #[test]
    fn a_chosen_game_only_returns_as_itself() {
        let a = Anchor::new(MATCH.into(), "League of Legends (TM) Client".into());
        let client = row(1, CLIENT, "League of Legends", 10);
        let game = row(5, MATCH, "League of Legends (TM) Client", 40);
        assert_eq!(hwnd(a.pick(None, &[client.clone()])), None);
        assert_eq!(hwnd(a.pick(None, &[client, game])), Some(5));
    }
    #[test]
    fn closing_a_browser_window_never_shows_another() {
        let chrome = r"c:\program files\google\chrome\application\chrome.exe";
        let a = Anchor::new(chrome.into(), "Video - Google Chrome".into());
        assert_eq!(
            hwnd(a.pick(None, &[row(2, chrome, "Bank - Google Chrome", 1)])),
            None
        );
    }
    #[test]
    fn shared_folders_are_not_an_installation() {
        for path in [
            r"c:\game.exe",
            r"c:\windows\system32\notepad.exe",
            r"c:\program files\game.exe",
            r"c:\users\me\desktop\game.exe",
            r"c:\users\me\onedrive\desktop\game.exe",
            r"c:\users\me\downloads\game.exe",
            r"\\server\share\game.exe",
        ] {
            assert_eq!(folder(path), None, "{path}");
        }
        assert_eq!(folder(CLIENT).unwrap(), r"c:\riot games\league of legends\");
        let a = Anchor::new(r"c:\riot games\lol\a.exe".into(), "A".into());
        assert!(
            !a.game(&row(1, r"c:\riot games\lol2\b.exe", "B", 1)),
            "similar folder name"
        );
    }
}
