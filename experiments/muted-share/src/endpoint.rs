//! Is a session still captured when the whole output device is muted?
//! Mutes the device first, plays a barely audible tone, then restores the old state.
use crate::{
    audio::{device_name, play, Com, State},
    selftest::{loopback, peak},
};
use std::{
    sync::atomic::Ordering::*,
    thread,
    time::Duration,
};
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Media::Audio::{Endpoints::IAudioEndpointVolume, *},
        System::Com::*,
    },
};

struct Restore(IAudioEndpointVolume, bool);
impl Drop for Restore {
    fn drop(&mut self) {
        let set = unsafe { self.0.SetMute(self.1, std::ptr::null()) };
        let now = unsafe { self.0.GetMute() }.map(|m| m.as_bool());
        println!("restored  original muted={} now={now:?} set={set:?}", self.1);
    }
}

unsafe fn id(d: &IMMDevice) -> Result<String> {
    let raw = d.GetId()?;
    let text = raw.to_string();
    CoTaskMemFree(Some(raw.as_ptr().cast()));
    Ok(text?)
}

pub fn run(s: &'static State, name: &str) -> Result<bool> {
    let _com = Com::init()?;
    let fail = |m: &str| Error::new(E_FAIL, m);
    unsafe {
        let list: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let all = list.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        let mut found = vec![];
        for i in 0..all.GetCount()? {
            let d = all.Item(i)?;
            if device_name(&d)?.contains(name) {
                found.push(d);
            }
        }
        let [device] = found.as_slice() else {
            return Err(fail("需要剛好一個符合名稱的輸出裝置"));
        };
        let target = id(device)?;
        for role in [eConsole, eMultimedia, eCommunications] {
            if id(&list.GetDefaultAudioEndpoint(eRender, role)?)? == target {
                return Err(fail("這是系統預設輸出，未變更"));
            }
        }
        let sessions = device.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None)?.GetSessionEnumerator()?;
        for i in 0..sessions.GetCount()? {
            if sessions.GetSession(i)?.GetState()? == AudioSessionStateActive {
                return Err(fail("裝置正在播放聲音，未變更"));
            }
        }
        let volume: IAudioEndpointVolume = device.Activate(CLSCTX_ALL, None)?;
        let before = volume.GetMute()?.as_bool();
        // Bit 1 set means the mute is done by the hardware or its driver.
        println!("device    {} hardware mute={}", device_name(device)?, volume.QueryHardwareSupport()? & 2 != 0);
        let _restore = Restore(volume.clone(), before);
        volume.SetMute(true, std::ptr::null())?;
        if !volume.GetMute()?.as_bool() {
            return Err(fail("裝置未靜音，未播放"));
        }

        *s.target.lock().unwrap() = target;
        s.want_mute.store(true, Release);
        let client = loopback()?;
        let format = WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: 2,
            nSamplesPerSec: 48000,
            nAvgBytesPerSec: 192000,
            nBlockAlign: 4,
            wBitsPerSample: 16,
            cbSize: 0,
        };
        client.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
            200000,
            0,
            &format,
            None,
        )?;
        let reader: IAudioCaptureClient = client.GetService()?;
        client.Start()?;
        let player = thread::spawn(|| play(s, 32. / 32768.));
        let measured = (|| -> Result<_> {
            peak(&reader, Duration::from_millis(1000))?;
            let quiet = peak(&reader, Duration::from_millis(2500))?.0;
            s.want_mute.store(false, Release);
            peak(&reader, Duration::from_millis(500))?;
            let heard = peak(&reader, Duration::from_millis(2500))?.0;
            Ok((quiet, heard, volume.GetMute()?.as_bool()))
        })();
        s.stop.store(true, Release);
        let _ = player.join();
        let (quiet, heard, held) = measured?;
        println!("player    {:?} frames={}", s.error.lock().unwrap(), s.frames.load(Relaxed));
        println!("session muted, device muted    peak {quiet}");
        println!("session audible, device muted  peak {heard} (sent 32)");
        println!("device stayed muted: {held}");
        let pass = held && quiet <= 1 && heard >= 8;
        println!("{}", if pass { "CAPTURED" } else { "NOT CAPTURED" });
        Ok(pass)
    }
}
