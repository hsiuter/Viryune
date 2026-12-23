//! Discord reads our stream before the device mute, so a muted physical output can carry
//! the relay without anyone hearing it. This module owns that mute and always undoes it.
use super::*;
use std::{
    fs::{self, File, OpenOptions},
    hash::{DefaultHasher, Hash, Hasher},
    io::{Read, Write},
    os::windows::fs::OpenOptionsExt,
    path::{Path, PathBuf},
};
use windows::Win32::Media::Audio::Endpoints::IAudioEndpointVolume;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Kind {
    /// Software endpoint such as Voicemeeter or VB-CABLE. Left alone.
    Virtual,
    /// Motherboard or display audio. Safe to pick automatically.
    Onboard,
    /// USB, Bluetooth or anything unrecognised. Muted, but only used when chosen by hand.
    Other,
}
impl Kind {
    fn from_bus(bus: &str) -> Self {
        match bus.to_ascii_uppercase().as_str() {
            "ROOT" | "SW" | "SWD" => Self::Virtual,
            "HDAUDIO" | "INTELAUDIO" => Self::Onboard,
            _ => Self::Other,
        }
    }
    pub fn muted(self) -> bool {
        self != Self::Virtual
    }
}
pub(super) unsafe fn kind(d: &IMMDevice) -> Kind {
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 24, // PKEY_Device_EnumeratorName
    };
    let mut buf = [0u16; 64];
    let read = d
        .OpenPropertyStore(STGM_READ)
        .and_then(|store| store.GetValue(&key))
        .and_then(|value| PropVariantToString(&value, &mut buf));
    if read.is_err() {
        return Kind::Other;
    }
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Kind::from_bus(&String::from_utf16_lossy(&buf[..len]))
}
/// The output used by the "auto" setting.
pub fn pick(routes: &[Route]) -> Option<&Route> {
    routes
        .iter()
        .find(|r| r.kind == Kind::Onboard && r.reason.is_none() && !r.unknown)
}

fn folder() -> PathBuf {
    #[cfg(test)]
    let root = std::env::temp_dir().join(format!("viryune-quiet-{}", std::process::id()));
    #[cfg(not(test))]
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    root.join("Viryune").join("muted")
}
/// Written before muting. Held open without sharing while in use, so a leftover file that
/// can be opened belongs to a run that ended without restoring the device.
struct Marker {
    file: Option<File>,
    path: PathBuf,
}
impl Marker {
    fn create(dir: &Path, endpoint: &str) -> std::io::Result<Self> {
        fs::create_dir_all(dir)?;
        let mut hash = DefaultHasher::new();
        endpoint.hash(&mut hash);
        let path = dir.join(format!("{:016x}.txt", hash.finish()));
        let mut file = OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(&path)?;
        file.write_all(endpoint.as_bytes())?;
        file.sync_all()?;
        Ok(Self { file: Some(file), path })
    }
    fn finish(mut self) {
        self.file = None;
        let _ = fs::remove_file(&self.path);
    }
}
fn recover_in(dir: &Path, unmute: impl Fn(&str) -> bool) {
    let Ok(entries) = fs::read_dir(dir) else { return };
    for path in entries.flatten().map(|e| e.path()) {
        let Ok(mut file) = OpenOptions::new().read(true).share_mode(0).open(&path) else {
            continue; // Still in use by a running copy.
        };
        let mut endpoint = String::new();
        // An empty file means we stopped before the mute, so there is nothing to undo.
        if file.read_to_string(&mut endpoint).is_ok() && (endpoint.is_empty() || unmute(&endpoint)) {
            drop(file);
            let _ = fs::remove_file(path);
        }
    }
}
/// Undo a mute left behind by a crash. A device that is unplugged stays queued.
pub(super) unsafe fn recover(list: &IMMDeviceEnumerator) {
    recover_in(&folder(), |endpoint| {
        list.GetDevice(&HSTRING::from(endpoint))
            .and_then(|d| d.Activate::<IAudioEndpointVolume>(CLSCTX_ALL, None))
            .and_then(|v| v.SetMute(false, std::ptr::null()))
            .is_ok()
    });
}

/// Keeps one device muted. Declare it before the stream, so the stream is released first.
pub(super) struct Quiet {
    volume: IAudioEndpointVolume,
    /// Present only if we changed the state and must change it back.
    marker: Option<Marker>,
}
impl Quiet {
    /// Returns None for virtual endpoints. An error means the device may be audible.
    pub unsafe fn engage(d: &IMMDevice, endpoint: &str) -> Result<Option<Self>> {
        if !kind(d).muted() {
            return Ok(None);
        }
        let volume: IAudioEndpointVolume = d.Activate(CLSCTX_ALL, None)?;
        let marker = if volume.GetMute()?.as_bool() {
            None
        } else {
            Some(
                Marker::create(&folder(), endpoint)
                    .map_err(|e| Error::new(E_FAIL, format!("無法記錄裝置靜音狀態：{e}")))?,
            )
        };
        let quiet = Self { volume, marker };
        quiet.volume.SetMute(true, std::ptr::null())?;
        if !quiet.held()? {
            return Err(Error::new(E_FAIL, "無法將裝置靜音，未轉送"));
        }
        Ok(Some(quiet))
    }
    pub unsafe fn held(&self) -> Result<bool> {
        Ok(self.volume.GetMute()?.as_bool())
    }
}
impl Drop for Quiet {
    fn drop(&mut self) {
        if let Some(marker) = self.marker.take() {
            // Let the last mixed samples leave the device before it becomes audible.
            thread::sleep(Duration::from_millis(60));
            if unsafe { self.volume.SetMute(false, std::ptr::null()) }.is_ok() {
                marker.finish();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::RefCell;

    #[test]
    fn only_software_endpoints_stay_audible() {
        assert!(!Kind::from_bus("ROOT").muted());
        assert!(!Kind::from_bus("swd").muted());
        for bus in ["HDAUDIO", "USB", "TUSBAUDIO_ENUM", "BTHENUM", ""] {
            assert!(Kind::from_bus(bus).muted(), "{bus}");
        }
    }
    #[test]
    fn auto_ignores_busy_unknown_usb_and_virtual_outputs() {
        let route = |name: &str, kind, reason, unknown| Route {
            endpoint: name.into(),
            name: name.into(),
            reason,
            unknown,
            lab: None,
            kind,
        };
        let mut routes = vec![
            route("cable", Kind::Virtual, None, false),
            route("usb", Kind::Other, None, false),
            route("default", Kind::Onboard, Some("系統預設輸出"), false),
            route("odd", Kind::Onboard, Some("無法檢查裝置"), true),
        ];
        assert!(pick(&routes).is_none());
        routes.push(route("realtek", Kind::Onboard, None, false));
        assert_eq!(pick(&routes).unwrap().endpoint, "realtek");
    }
    #[test]
    fn leftover_mutes_are_undone_once_and_active_ones_are_kept() {
        let dir = folder().join(format!("{:?}", GUID::new().unwrap()));
        let seen = RefCell::new(vec![]);
        let undo = |ok: bool| {
            recover_in(&dir, |id| {
                seen.borrow_mut().push(id.to_owned());
                ok
            })
        };
        undo(true);
        let marker = Marker::create(&dir, "{device}").unwrap();
        undo(true);
        assert!(seen.borrow().is_empty(), "in use");
        drop(marker); // A crash closes the handle but leaves the file.
        undo(false);
        undo(true);
        undo(true);
        assert_eq!(*seen.borrow(), ["{device}", "{device}"]);
        Marker::create(&dir, "{device}").unwrap().finish();
        undo(true);
        assert_eq!(seen.borrow().len(), 2);
        fs::remove_dir_all(dir).unwrap();
    }

    /// Full relay from a near-silent helper process, on real hardware.
    /// VIRYUNE_TONE: path of experiments/muted-share tone-child.exe.
    #[test]
    #[ignore = "Mutes an idle onboard output for a few seconds"]
    fn relay_through_muted_device() {
        let _com = Com::init().unwrap();
        let routes = routes().unwrap();
        let route = pick(&routes).expect("no idle onboard output");
        println!("device {}", route.name);
        let volume: IAudioEndpointVolume = unsafe {
            devices()
                .and_then(|l| l.GetDevice(&HSTRING::from(&route.endpoint)))
                .and_then(|d| d.Activate(CLSCTX_ALL, None))
                .unwrap()
        };
        let mute = || unsafe { volume.GetMute().unwrap().as_bool() };
        assert!(!mute(), "unmute the device before this test");
        let mut tone = std::process::Command::new(std::env::var_os("VIRYUNE_TONE").unwrap())
            .arg("0.001")
            .stdin(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        thread::sleep(Duration::from_millis(700));
        let result = std::panic::catch_unwind(|| {
            let open = || {
                let s = Session::live(tone.id(), route.endpoint.clone(), 100, false).unwrap();
                for _ in 0..150 {
                    if s.poll(100).unwrap().0 {
                        return s;
                    }
                    thread::sleep(Duration::from_millis(20));
                }
                panic!("not ready: {}", s.retry_notice());
            };
            // The helper is our child, so the probe hears it even without a relay.
            let probe = Session::probe().unwrap();
            thread::sleep(Duration::from_millis(500));
            let _ = probe.poll(100);
            thread::sleep(Duration::from_millis(2200));
            let source = probe.poll(100).unwrap().1;
            let session = open();
            assert!(mute());
            thread::sleep(Duration::from_millis(300));
            let _ = probe.poll(100);
            thread::sleep(Duration::from_millis(2200));
            let peak = probe.poll(100).unwrap().1;
            println!("read back: source only {source}, with muted relay {peak}");
            assert!((20..50).contains(&source));
            assert!(peak >= source + 20, "relay not captured");
            drop(session);
            assert!(!mute(), "restored when the session is dropped");

            let session = open();
            unsafe { volume.SetMute(false, std::ptr::null()).unwrap() };
            thread::sleep(Duration::from_millis(300));
            let stopped = session.poll(100).unwrap_err();
            println!("after manual unmute: {stopped}");
            let _ = session.output_stats();
            thread::sleep(Duration::from_millis(300));
            assert_eq!(session.output_stats(), (0, 0));
            drop(session);
            assert!(!mute());

            println!("channel test: {}", lab::test_route(route.endpoint.clone(), false).unwrap());
            assert!(!mute());
        });
        drop(tone.stdin.take());
        let _ = tone.wait();
        unsafe { volume.SetMute(false, std::ptr::null()).unwrap() };
        result.unwrap();
    }
}
