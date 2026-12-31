use std::{
    mem::{size_of, ManuallyDrop},
    sync::{
        atomic::{AtomicBool, AtomicU32, Ordering::*},
        mpsc, Arc, Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::*,
        System::{
            Com::{StructuredStorage::*, *},
            Diagnostics::ToolHelp::*,
            Threading::*,
            Variant::VT_BLOB,
        },
        UI::WindowsAndMessaging::*,
    },
};

unsafe extern "system" fn collect(hwnd: HWND, ctx: LPARAM) -> BOOL {
    let mut pid = 0;
    GetWindowThreadProcessId(hwnd, Some(&mut pid));
    if pid != 0 && pid != std::process::id() && IsWindowVisible(hwnd).as_bool() {
        let mut buf = [0u16; 512];
        let len = GetWindowTextW(hwnd, &mut buf);
        if len > 0 {
            let list = &mut *(ctx.0 as *mut Vec<(u32, String)>);
            if !list.iter().any(|(id, _)| *id == pid) {
                list.push((pid, String::from_utf16_lossy(&buf[..len as usize])))
            }
        }
    }
    TRUE
}
pub fn games() -> Result<Vec<(u32, String)>> {
    let mut out: Vec<(u32, String)> = Vec::new();
    unsafe { EnumWindows(Some(collect), LPARAM(std::ptr::addr_of_mut!(out) as isize))? }
    // Keep window selection available even if an endpoint is unavailable.
    if let Ok(Ok(ids)) = thread::spawn(active_sessions).join() {
        let names = process_names();
        for pid in ids {
            if let Some((_, title)) = out.iter_mut().find(|(id, _)| *id == pid) {
                title.insert_str(0, "[音訊] ");
            } else {
                let name = names
                    .get(&pid)
                    .map(String::as_str)
                    .unwrap_or("無視窗音訊來源");
                out.push((pid, format!("[音訊] {name}")));
            }
        }
    }
    Ok(out)
}
fn process_names() -> std::collections::HashMap<u32, String> {
    let mut names = std::collections::HashMap::new();
    unsafe {
        let Ok(handle) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else {
            return names;
        };
        let snapshot = Process(handle);
        let mut entry = PROCESSENTRY32W {
            dwSize: size_of::<PROCESSENTRY32W>() as u32,
            ..Default::default()
        };
        let mut more = Process32FirstW(snapshot.0, &mut entry);
        while more.is_ok() {
            let len = entry
                .szExeFile
                .iter()
                .position(|v| *v == 0)
                .unwrap_or(entry.szExeFile.len());
            names.insert(
                entry.th32ProcessID,
                String::from_utf16_lossy(&entry.szExeFile[..len]),
            );
            more = Process32NextW(snapshot.0, &mut entry);
        }
    }
    names
}
fn active_sessions() -> Result<std::collections::BTreeSet<u32>> {
    let _com = Com::init()?;
    let mut ids = std::collections::BTreeSet::new();
    unsafe {
        let list = devices()?.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..list.GetCount()? {
            let Ok(sessions) = list
                .Item(i)
                .and_then(|d| d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None))
                .and_then(|manager| manager.GetSessionEnumerator())
            else {
                continue;
            };
            for j in 0..sessions.GetCount().unwrap_or(0) {
                let Ok(session) = sessions.GetSession(j) else {
                    continue;
                };
                if session.GetState().ok() != Some(AudioSessionStateActive) {
                    continue;
                }
                if let Ok(pid) = session
                    .cast::<IAudioSessionControl2>()
                    .and_then(|s| s.GetProcessId())
                {
                    if pid != 0 && pid != std::process::id() {
                        ids.insert(pid);
                    }
                }
            }
        }
    }
    Ok(ids)
}
struct Com;
impl Com {
    fn init() -> Result<Self> {
        unsafe { CoInitializeEx(None, COINIT_MULTITHREADED).ok()? };
        Ok(Self)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        unsafe { CoUninitialize() }
    }
}
unsafe fn devices() -> Result<IMMDeviceEnumerator> {
    CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)
}
unsafe fn id(d: &IMMDevice) -> Result<String> {
    let raw = d.GetId()?;
    let value = raw.to_string();
    CoTaskMemFree(Some(raw.as_ptr().cast()));
    Ok(value?)
}
unsafe fn outputs_inner() -> Result<Vec<(String, String)>> {
    let enumerator = devices()?;
    let list = enumerator.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
    let mut result = vec![];
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),
        pid: 14,
    };
    for i in 0..list.GetCount()? {
        let d = list.Item(i)?;
        let value = d.OpenPropertyStore(STGM_READ)?.GetValue(&key)?;
        let mut buf = [0u16; 512];
        let read = PropVariantToString(&value, &mut buf);

        read?;
        result.push((
            id(&d)?,
            String::from_utf16_lossy(&buf[..buf.iter().position(|x| *x == 0).unwrap_or(buf.len())]),
        ));
    }
    Ok(result)
}
pub fn outputs() -> Result<Vec<(String, String)>> {
    thread::spawn(|| {
        let _com = Com::init()?;
        unsafe { outputs_inner() }
    })
    .join()
    .map_err(|_| Error::from(E_FAIL))?
}

// The default output and active playback devices make poor relay targets.
// A virtual output can still be monitored by a mixer outside this process.
pub struct Route {
    pub endpoint: String,
    pub name: String,
    pub reason: Option<&'static str>,
    pub unknown: bool,
    pub lab: Option<lab::Endpoint>,
    pub kind: quiet::Kind,
}
unsafe fn blocked(d: &IMMDevice, defaults: &[String]) -> Result<Option<&'static str>> {
    if defaults.contains(&id(d)?) {
        return Ok(Some("系統預設輸出"));
    }
    let manager: IAudioSessionManager2 = d
        .Activate(CLSCTX_ALL, None)
        .map_err(|e| Error::new(e.code(), format!("IAudioSessionManager2: {e}")))?;
    let sessions = manager.GetSessionEnumerator()?;
    for i in 0..sessions.GetCount()? {
        let session = sessions.GetSession(i)?;
        if session.GetState()? == AudioSessionStateActive {
            return Ok(Some("已有音訊播放"));
        }
    }
    Ok(None)
}
unsafe fn default_ids(enumerator: &IMMDeviceEnumerator) -> Vec<String> {
    [eConsole, eMultimedia, eCommunications]
        .into_iter()
        .filter_map(|role| {
            enumerator
                .GetDefaultAudioEndpoint(eRender, role)
                .and_then(|d| id(&d))
                .ok()
        })
        .collect()
}
pub fn routes() -> Result<Vec<Route>> {
    thread::spawn(|| unsafe {
        let _com = Com::init()?;
        let enumerator = devices()?;
        quiet::recover(&enumerator);
        let defaults = default_ids(&enumerator);
        Ok(outputs_inner()?
            .into_iter()
            .map(|(endpoint, name)| {
                let device = enumerator.GetDevice(&HSTRING::from(&endpoint));
                let lab = device.as_ref().ok().and_then(|d| lab::identify(d));
                let kind = device.as_ref().map_or(quiet::Kind::Other, |d| quiet::kind(d));
                let check = device.and_then(|d| blocked(&d, &defaults));
                let unknown = check.is_err();
                let reason = check.unwrap_or_else(|e| {
                    if std::env::args().any(|s| s == "--routes") {
                        eprintln!("{name}: {e}");
                    }
                    Some("無法檢查裝置")
                });
                Route {
                    lab,
                    kind,
                    unknown,
                    endpoint,
                    name,
                    reason,
                }
            })
            .collect())
    })
    .join()
    .map_err(|_| Error::from(E_FAIL))?
}

// Signal the waiting MTA thread. Keep interface retrieval and use on that thread.
#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Completed(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Completed_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}
unsafe fn capture(pid: u32) -> Result<IAudioClient> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: pid,
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // VT_BLOB borrows stack memory only for activation. Do not call PropVariantClear on it.
    let props = ManuallyDrop::new(PROPVARIANT {
        Anonymous: PROPVARIANT_0 {
            Anonymous: ManuallyDrop::new(PROPVARIANT_0_0 {
                vt: VT_BLOB,
                Anonymous: PROPVARIANT_0_0_0 {
                    blob: BLOB {
                        cbSize: size_of::<AUDIOCLIENT_ACTIVATION_PARAMS>() as u32,
                        pBlobData: std::ptr::addr_of_mut!(params).cast(),
                    },
                },
                ..Default::default()
            }),
        },
    });
    let (tx, rx) = mpsc::channel();
    let callback: IActivateAudioInterfaceCompletionHandler = Completed(tx).into();
    let op = ActivateAudioInterfaceAsync(
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        &IAudioClient::IID,
        Some(&*props),
        &callback,
    )?;
    rx.recv_timeout(Duration::from_secs(6))
        .map_err(|_| Error::new(E_FAIL, "Audio activation timed out"))?;
    let mut hr = HRESULT(0);
    let mut obj = None;
    op.GetActivateResult(&mut hr, &mut obj)?;
    hr.ok()?;
    obj.ok_or_else(|| Error::from(E_POINTER))?.cast()
}

#[derive(Default)]
struct Shared {
    stop: AtomicBool,
    gain: AtomicU32,
    peak: AtomicU32,
    ready: AtomicBool,
    error: Mutex<Option<String>>,
    retry: Mutex<String>,
    dropped: AtomicU32,
    written: AtomicU32,
    output_peak: AtomicU32,
    guarded: bool,
    confirmed_unknown: bool,
}
/// The second field is set for relays, whose thread must finish restoring the device.
pub struct Session(Arc<Shared>, Option<thread::JoinHandle<()>>);
impl Session {
    // A separate capture of this process only. Never render the probe back into itself.
    pub fn probe() -> Result<Self> {
        Self::launch(std::process::id(), String::new(), 100, false, false)
    }
    pub fn start(pid: u32, endpoint: String, gain: u32) -> Result<Self> {
        Self::launch(pid, endpoint, gain, false, false)
    }
    pub fn live(pid: u32, endpoint: String, gain: u32, confirmed_unknown: bool) -> Result<Self> {
        Self::launch(pid, endpoint, gain, true, confirmed_unknown)
    }
    fn launch(
        pid: u32,
        endpoint: String,
        gain: u32,
        guarded: bool,
        confirmed_unknown: bool,
    ) -> Result<Self> {
        if pid == std::process::id() && !endpoint.is_empty() {
            return Err(Error::new(E_INVALIDARG, "Audio feedback loop"));
        }
        if pid != std::process::id() && !games()?.iter().any(|w| w.0 == pid) {
            return Err(Error::new(E_INVALIDARG, "Select a running game"));
        }
        let state = Arc::new(Shared {
            guarded,
            confirmed_unknown,
            ..Default::default()
        });
        state.gain.store(gain.min(100), Relaxed);
        let worker = state.clone();
        let relays = !endpoint.is_empty();
        let handle = thread::spawn(move || {
            let mut first = true;
            while !worker.stop.load(Acquire) {
                let Err(e) = (unsafe { run(pid, &endpoint, &worker, first) }) else {
                    break;
                };
                if !worker.guarded
                    || endpoint.is_empty()
                    || matches!(e.code(), E_INVALIDARG | E_ABORT)
                {
                    let text = if e.code() == E_ABORT { e.message() } else { e.to_string() };
                    *worker.error.lock().unwrap() = Some(text);
                    break;
                }
                first = false;
                *worker.retry.lock().unwrap() =
                    format!("轉送暫停，僅重試原裝置。若狀態不明，請停止輸出後重新確認。{e}");
                worker.ready.store(false, Release);
                for _ in 0..30 {
                    if worker.stop.load(Acquire) {
                        return;
                    }
                    thread::sleep(Duration::from_millis(100))
                }
            }
        });
        Ok(Self(state, relays.then_some(handle)))
    }
    pub fn set_gain(&self, gain: u32) {
        self.0.gain.store(gain.min(100), Relaxed)
    }
    pub fn retry_notice(&self) -> String {
        self.0.retry.lock().unwrap().clone()
    }
    pub fn output_stats(&self) -> (u32, u32) {
        (
            self.0.output_peak.swap(0, Relaxed),
            self.0.written.swap(0, Relaxed),
        )
    }
    pub fn poll(&self, gain: u32) -> std::result::Result<(bool, u32, u32), String> {
        if let Some(e) = self.0.error.lock().unwrap().as_ref() {
            return Err(e.clone());
        }
        self.0.gain.store(gain.min(100), Relaxed);
        Ok((
            self.0.ready.load(Relaxed),
            self.0.peak.swap(0, Relaxed),
            self.0.dropped.load(Relaxed),
        ))
    }
}
impl Drop for Session {
    fn drop(&mut self) {
        self.0.stop.store(true, Release);
        if let Some(worker) = self.1.take() {
            for _ in 0..200 {
                if worker.is_finished() {
                    break;
                }
                thread::sleep(Duration::from_millis(10));
            }
        }
    }
}
struct Process(HANDLE);
impl Drop for Process {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
const FORMAT: WAVEFORMATEX = WAVEFORMATEX {
    wFormatTag: 1,
    nChannels: 2,
    nSamplesPerSec: 48000,
    nAvgBytesPerSec: 192000,
    nBlockAlign: 4,
    wBitsPerSample: 16,
    cbSize: 0,
};
/// Not a fault when the output waits for the game to return.
pub const ENDED: &str = "Game process ended";
fn scaled(sample: i16, gain: u32) -> i16 {
    (sample as i32 * gain.min(100) as i32 / 100) as i16
}
unsafe fn run(pid: u32, endpoint: &str, state: &Shared, first: bool) -> Result<()> {
    let _com = Com::init()?;
    // Waiting for process exit is optional. WASAPI handles capture permissions independently.
    let process = OpenProcess(PROCESS_SYNCHRONIZE, false, pid)
        .ok()
        .map(Process);
    let input =
        capture(pid).map_err(|e| Error::new(e.code(), format!("WASAPI activation: {e}")))?;
    input.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
        200000,
        0,
        &FORMAT,
        None,
    )?;
    let reader: IAudioCaptureClient = input.GetService()?;
    // Declared before the stream: on any exit the stream closes first, then the mute lifts.
    let mut quiet = None;
    let mut defaults_check = None;
    let output = if endpoint.is_empty() {
        None
    } else {
        let enumerator = devices()?;
        let d = enumerator.GetDevice(&HSTRING::from(endpoint))?;
        if state.guarded {
            let defaults = default_ids(&enumerator);
            if defaults.is_empty() || defaults.iter().any(|item| item == endpoint) {
                return Err(Error::new(E_FAIL, "無法排除預設裝置"));
            }
            match blocked(&d, &defaults) {
                Ok(Some(reason)) => return Err(Error::new(E_FAIL, reason)),
                Err(e) if !(first && state.confirmed_unknown) => return Err(e),
                _ => {}
            }
            quiet::recover(&enumerator);
            quiet = quiet::Quiet::engage(&d, endpoint)?;
        }
        let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            800000,
            0,
            &FORMAT,
            None,
        )?;
        let writer: IAudioRenderClient = client.GetService()?;
        let capacity = client.GetBufferSize()?;
        // Queue 20 ms of silence to absorb polling jitter before the first packet.
        let lead = 960.min(capacity / 2);
        if lead > 0 {
            writer.GetBuffer(lead)?;
            writer.ReleaseBuffer(lead, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
        }
        client.Start()?;
        if quiet.is_some() {
            defaults_check = Some(enumerator);
        }
        Some((client, writer, capacity))
    };
    if state.stop.load(Acquire) {
        return Ok(());
    }
    input.Start()?;
    state.retry.lock().unwrap().clear();
    state.ready.store(true, Release);
    let (mut checked, mut ticks) = (Instant::now(), 0u32);
    while !state.stop.load(Acquire) {
        if process
            .as_ref()
            .is_some_and(|p| WaitForSingleObject(p.0, 0) != WAIT_TIMEOUT)
        {
            return Err(Error::new(E_INVALIDARG, ENDED));
        }
        if let (Some(q), Some((client, _, _))) = (&quiet, &output) {
            if checked.elapsed() >= Duration::from_millis(10) {
                checked = Instant::now();
                ticks += 1;
                // Drop what is queued at once. Retrying would mute the device again
                // against the user's wish.
                if !q.held()? {
                    client.Stop()?;
                    return Err(Error::new(
                        E_ABORT,
                        "轉送裝置的靜音已被取消，為避免喇叭出聲，已停止轉送。請停止輸出後重新開始。",
                    ));
                }
                if ticks % 100 == 0
                    && defaults_check
                        .as_ref()
                        .is_some_and(|l| default_ids(l).iter().any(|item| item == endpoint))
                {
                    client.Stop()?;
                    return Err(Error::new(
                        E_ABORT,
                        "轉送裝置已成為 Windows 預設輸出，已停止轉送並還原靜音。請停止輸出後改選其他裝置。",
                    ));
                }
            }
        }
        if reader.GetNextPacketSize()? == 0 {
            thread::sleep(Duration::from_millis(3));
            continue;
        }
        let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
        reader.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
        if n == 0 {
            continue;
        }
        let silent = flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null();
        let samples = if silent {
            &[][..]
        } else {
            std::slice::from_raw_parts(data.cast::<i16>(), n as usize * 2)
        };
        let gain = state.gain.load(Relaxed);
        let peak = samples
            .iter()
            .map(|v| v.unsigned_abs() as u32)
            .max()
            .unwrap_or(0);
        state.peak.fetch_max(peak, Relaxed);
        let result = (|| -> Result<()> {
            if let Some((client, writer, capacity)) = &output {
                if capacity.saturating_sub(client.GetCurrentPadding()?) < n {
                    state.dropped.fetch_add(1, Relaxed);
                    return Ok(());
                }
                let dst = writer.GetBuffer(n)?.cast::<i16>();
                if !silent && gain > 0 {
                    for (i, v) in samples.iter().enumerate() {
                        dst.add(i).write(scaled(*v, gain));
                    }
                }
                writer.ReleaseBuffer(
                    n,
                    if silent || gain == 0 {
                        AUDCLNT_BUFFERFLAGS_SILENT.0 as u32
                    } else {
                        0
                    },
                )?;
                state.written.fetch_add(n, Relaxed);
                state.output_peak.fetch_max(peak * gain / 100, Relaxed);
            }
            Ok(())
        })();
        reader.ReleaseBuffer(n)?;
        result?;
    }
    input.Stop()?;
    if let Some((client, _, _)) = output {
        client.Stop()?
    }
    Ok(())
}

#[test]
#[ignore = "requires a Windows playback endpoint"]
fn silent_render_smoke() -> Result<()> {
    let _com = Com::init()?;
    unsafe {
        let d = devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY,
            800000,
            0,
            &FORMAT,
            None,
        )?;
        let writer: IAudioRenderClient = client.GetService()?;
        let n = client.GetBufferSize()?.min(960);
        writer.GetBuffer(n)?;
        writer.ReleaseBuffer(n, AUDCLNT_BUFFERFLAGS_SILENT.0 as u32)?;
        client.Start()?;
        thread::sleep(Duration::from_millis(50));
        client.Stop()?;
    }
    Ok(())
}
#[test]
fn volume_limits() {
    assert_eq!(scaled(-32768, 100), -32768);
    assert_eq!(scaled(32767, 200), 32767);
    assert_eq!(scaled(24000, 50), 12000);
    assert_eq!(scaled(-123, 0), 0)
}
#[test]
fn reject_feedback() {
    assert!(Session::live(std::process::id(), "device".into(), 80, false).is_err());
}
#[test]
fn probe_without_rendering() {
    let probe = Session::probe().unwrap();
    for _ in 0..100 {
        let (ready, _, _) = probe.poll(100).unwrap();
        if ready {
            assert_eq!(probe.output_stats(), (0, 0));
            return;
        }
        thread::sleep(Duration::from_millis(20));
    }
    panic!("probe did not start")
}
#[test]
fn activate_own_silent_process() {
    let _com = Com::init().unwrap();
    unsafe {
        let client = capture(std::process::id()).unwrap();
        client
            .Initialize(
                AUDCLNT_SHAREMODE_SHARED,
                AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
                200000,
                0,
                &FORMAT,
                None,
            )
            .unwrap();
        client.Start().unwrap();
        client.Stop().unwrap()
    }
}

#[cfg(test)]
mod experiment;
pub mod lab;
pub mod quiet;
