//! Plays a test pattern into its own, normally muted, session on the default output.
use std::{
    sync::{
        atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering::*},
        Mutex,
    },
    thread,
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::{
            Com::{StructuredStorage::*, *},
            LibraryLoader::GetModuleHandleW,
        },
    },
};

pub struct State {
    pub stop: AtomicBool,
    pub restart: AtomicBool,
    /// Another process is the sound source, so keep our own stream closed.
    pub idle: AtomicBool,
    /// What the user asked for. The session is only audible when this is false.
    pub want_mute: AtomicBool,
    /// What Windows reports for our session.
    pub muted: AtomicBool,
    pub running: AtomicBool,
    pub frames: AtomicU64,
    /// Bit 0: left tone is playing, bit 1: right tone is playing.
    pub side: AtomicU32,
    pub hook_loaded: AtomicBool,
    pub hook_seen: AtomicBool,
    pub audio_patched: AtomicBool,
    pub patch_seen: AtomicBool,
    /// Endpoint ID to play to. Empty means the current default output.
    pub target: Mutex<String>,
    pub device: Mutex<String>,
    pub error: Mutex<String>,
}
impl State {
    pub const fn new() -> Self {
        Self {
            stop: AtomicBool::new(false),
            restart: AtomicBool::new(false),
            idle: AtomicBool::new(false),
            want_mute: AtomicBool::new(true),
            muted: AtomicBool::new(false),
            running: AtomicBool::new(false),
            frames: AtomicU64::new(0),
            side: AtomicU32::new(0),
            hook_loaded: AtomicBool::new(false),
            hook_seen: AtomicBool::new(false),
            audio_patched: AtomicBool::new(false),
            patch_seen: AtomicBool::new(false),
            target: Mutex::new(String::new()),
            device: Mutex::new(String::new()),
            error: Mutex::new(String::new()),
        }
    }
}

pub struct Com;
impl Com {
    pub fn init() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}

/// Two second cycle: left 660 Hz, then right 880 Hz, then a pause.
/// Returns (left, right) in -1..1 before the level is applied.
pub fn pattern(frame: u64, rate: u32) -> (f32, f32) {
    let t = (frame % (rate as u64 * 2)) as f32 / rate as f32;
    let burst = |start: f32, hz: f32| {
        let x = t - start;
        if !(0. ..0.6).contains(&x) {
            return 0.;
        }
        let fade = (x / 0.01).min((0.6 - x) / 0.01).min(1.);
        (std::f32::consts::TAU * hz * x).sin() * fade
    };
    (burst(0., 660.), burst(0.8, 880.))
}

/// The entry points Discord would have to intercept to read our samples.
/// Compared with a snapshot taken at startup, before any sharing.
struct Entry {
    slot: usize,
    target: usize,
    bytes: [u8; 16],
}
unsafe fn entry(object: &IAudioRenderClient, slot: usize) -> Entry {
    let vtable = *(object.as_raw() as *const *const usize);
    let target = *vtable.add(slot);
    Entry { slot, target, bytes: *(target as *const [u8; 16]) }
}
impl Entry {
    unsafe fn changed(&self, object: &IAudioRenderClient) -> bool {
        let now = entry(object, self.slot);
        now.target != self.target || now.bytes != self.bytes
    }
}

pub unsafe fn device_name(d: &IMMDevice) -> Result<String> {
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    let value = d.OpenPropertyStore(STGM_READ)?.GetValue(&key)?;
    let mut buf = [0u16; 256];
    PropVariantToString(&value, &mut buf)?;
    let len = buf.iter().position(|c| *c == 0).unwrap_or(buf.len());
    Ok(String::from_utf16_lossy(&buf[..len]))
}

struct Format(*mut WAVEFORMATEX);
impl Drop for Format {
    fn drop(&mut self) {
        unsafe { CoTaskMemFree(Some(self.0.cast())) }
    }
}
unsafe fn is_float(f: *const WAVEFORMATEX) -> bool {
    let base = f.read_unaligned();
    // KSDATAFORMAT_SUBTYPE_IEEE_FLOAT
    let float = GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
    let (tag, bits, extra) = (base.wFormatTag, base.wBitsPerSample, base.cbSize);
    bits == 32
        && (tag == 3
            || (tag == 0xFFFE && extra >= 22 && {
                let sub = std::ptr::addr_of!((*f.cast::<WAVEFORMATEXTENSIBLE>()).SubFormat);
                sub.read_unaligned() == float
            }))
}

/// Keeps a stream alive until `stop`, reopening it after errors or on request.
pub fn play(s: &State, level: f32) {
    let com = Com::init();
    if let Err(e) = com {
        *s.error.lock().unwrap() = e.to_string();
        return;
    }
    let mut baseline = None;
    while !s.stop.load(Acquire) {
        if s.idle.load(Acquire) {
            thread::sleep(Duration::from_millis(20));
            continue;
        }
        s.restart.store(false, Release);
        let result = unsafe { stream(s, level, &mut baseline) };
        s.running.store(false, Release);
        s.side.store(0, Relaxed);
        if let Err(e) = result {
            *s.error.lock().unwrap() = format!("{e}，2 秒後重試");
            for _ in 0..20 {
                if s.stop.load(Acquire) || s.restart.load(Acquire) {
                    break;
                }
                thread::sleep(Duration::from_millis(100));
            }
        }
    }
}

unsafe fn stream(s: &State, level: f32, baseline: &mut Option<[Entry; 2]>) -> Result<()> {
    let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
    let target = s.target.lock().unwrap().clone();
    let device = if target.is_empty() {
        list.GetDefaultAudioEndpoint(eRender, eMultimedia)?
    } else {
        list.GetDevice(&HSTRING::from(target))?
    };
    *s.device.lock().unwrap() = device_name(&device).unwrap_or_else(|_| "預設輸出".into());

    let client: IAudioClient = device.Activate(CLSCTX_ALL, None)?;
    let format = Format(client.GetMixFormat()?);
    if !is_float(format.0) {
        return Err(Error::new(E_FAIL, "預設輸出的混音格式不是 32 位元浮點"));
    }
    let f = format.0.read_unaligned();
    let (rate, channels) = (f.nSamplesPerSec, f.nChannels as usize);
    // Own session and no persistence, so Windows never remembers this mute for the exe.
    let session = GUID::new()?;
    client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_NOPERSIST,
        1_000_000,
        0,
        format.0,
        Some(&session),
    )?;
    let volume: ISimpleAudioVolume = client.GetService()?;
    volume.SetMute(s.want_mute.load(Acquire), std::ptr::null())?;
    let writer: IAudioRenderClient = client.GetService()?;
    // IUnknown occupies slots 0..=2, then GetBuffer and ReleaseBuffer.
    let base = baseline.get_or_insert_with(|| [entry(&writer, 3), entry(&writer, 4)]);
    let capacity = client.GetBufferSize()?;

    let mut started = false;
    let mut frame = 0u64;
    while !s.stop.load(Acquire) && !s.restart.load(Acquire) && !s.idle.load(Acquire) {
        let want = s.want_mute.load(Acquire);
        let mut muted = volume.GetMute()?.as_bool();
        if muted != want {
            volume.SetMute(want, std::ptr::null())?;
            muted = volume.GetMute()?.as_bool();
        }
        s.muted.store(muted, Release);

        let loaded = GetModuleHandleW(w!("DiscordHook64.dll")).is_ok();
        s.hook_loaded.store(loaded, Relaxed);
        s.hook_seen.fetch_or(loaded, Relaxed);
        let patched = base.iter().any(|e| e.changed(&writer));
        s.audio_patched.store(patched, Relaxed);
        s.patch_seen.fetch_or(patched, Relaxed);

        let n = capacity.saturating_sub(client.GetCurrentPadding()?);
        if n > 0 {
            let out = writer.GetBuffer(n)?.cast::<f32>();
            // Never send a tone while the session is audible against the user's choice.
            let gain = if want && !muted { 0. } else { level };
            let mut side = 0;
            for i in 0..n as usize {
                let (l, r) = pattern(frame + i as u64, rate);
                side |= (l != 0.) as u32 | ((r != 0.) as u32) << 1;
                for c in 0..channels {
                    let v = match (channels, c) {
                        (1, _) => (l + r) * 0.5,
                        (_, 0) => l,
                        (_, 1) => r,
                        _ => 0.,
                    };
                    out.add(i * channels + c).write(v * gain);
                }
            }
            writer.ReleaseBuffer(n, 0)?;
            s.side.store(side, Relaxed);
            frame += n as u64;
            s.frames.fetch_add(n as u64, Relaxed);
        }
        if !started {
            client.Start()?;
            started = true;
            s.running.store(true, Release);
            s.error.lock().unwrap().clear();
        }
        thread::sleep(Duration::from_millis(10));
    }
    client.Stop()
}

#[test]
fn pattern_keeps_sides_apart() {
    let rate = 48000;
    let peak = |from: u64, to: u64| {
        (from..to).map(|i| pattern(i, rate)).fold((0f32, 0f32), |p, v| {
            (p.0.max(v.0.abs()), p.1.max(v.1.abs()))
        })
    };
    let left = peak(0, 28800);
    let right = peak(38400, 67200);
    assert!(left.0 > 0.9 && left.1 == 0.);
    assert!(right.1 > 0.9 && right.0 == 0.);
    assert_eq!(peak(67300, 96000), (0., 0.));
}
