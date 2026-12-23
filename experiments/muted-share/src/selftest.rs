//! Reads this process back through Windows process loopback at a barely audible level.
//! Confirms that the mute is real. It says nothing about what Discord hears.
use crate::{
    audio::{play, Com, State},
    child::Source,
};
use std::{
    mem::{size_of, ManuallyDrop},
    sync::{atomic::Ordering::*, mpsc},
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
            Variant::VT_BLOB,
        },
    },
};

#[implement(IActivateAudioInterfaceCompletionHandler)]
struct Done(mpsc::Sender<()>);
impl IActivateAudioInterfaceCompletionHandler_Impl for Done_Impl {
    fn ActivateCompleted(&self, _: Ref<IActivateAudioInterfaceAsyncOperation>) -> Result<()> {
        let _ = self.0.send(());
        Ok(())
    }
}

pub unsafe fn loopback() -> Result<IAudioClient> {
    let mut params = AUDIOCLIENT_ACTIVATION_PARAMS {
        ActivationType: AUDIOCLIENT_ACTIVATION_TYPE_PROCESS_LOOPBACK,
        Anonymous: AUDIOCLIENT_ACTIVATION_PARAMS_0 {
            ProcessLoopbackParams: AUDIOCLIENT_PROCESS_LOOPBACK_PARAMS {
                TargetProcessId: std::process::id(),
                ProcessLoopbackMode: PROCESS_LOOPBACK_MODE_INCLUDE_TARGET_PROCESS_TREE,
            },
        },
    };
    // The blob borrows stack memory, so it must never be cleared.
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
    let handler: IActivateAudioInterfaceCompletionHandler = Done(tx).into();
    let op = ActivateAudioInterfaceAsync(
        VIRTUAL_AUDIO_DEVICE_PROCESS_LOOPBACK,
        &IAudioClient::IID,
        Some(&*props),
        &handler,
    )?;
    rx.recv_timeout(Duration::from_secs(6))
        .map_err(|_| Error::new(E_FAIL, "Loopback activation timed out"))?;
    let (mut hr, mut object) = (HRESULT(0), None);
    op.GetActivateResult(&mut hr, &mut object)?;
    hr.ok()?;
    object.ok_or_else(|| Error::from(E_POINTER))?.cast()
}

pub unsafe fn peak(reader: &IAudioCaptureClient, time: Duration) -> Result<(u16, u64)> {
    let (end, mut peak, mut frames) = (Instant::now() + time, 0, 0);
    while Instant::now() < end {
        while reader.GetNextPacketSize()? > 0 {
            let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
            reader.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
            if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 == 0 && !data.is_null() {
                let samples = std::slice::from_raw_parts(data.cast::<i16>(), n as usize * 2);
                peak = samples.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0).max(peak);
            }
            frames += n as u64;
            reader.ReleaseBuffer(n)?;
        }
        thread::sleep(Duration::from_millis(5));
    }
    Ok((peak, frames))
}

pub fn run(s: &'static State) -> Result<bool> {
    let _com = Com::init()?;
    let player = thread::spawn(|| play(s, 32. / 32768.));
    let result = unsafe {
        (|| -> Result<_> {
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
            peak(&reader, Duration::from_millis(500))?;
            let muted = peak(&reader, Duration::from_millis(2500))?;
            let reported = s.muted.load(Acquire);
            s.want_mute.store(false, Release);
            peak(&reader, Duration::from_millis(500))?;
            let audible = peak(&reader, Duration::from_millis(2500))?;
            s.want_mute.store(true, Release);
            thread::sleep(Duration::from_millis(100));
            // Only other processes make sound from here on. They start after the capture did.
            s.idle.store(true, Release);
            peak(&reader, Duration::from_millis(700))?;
            let idle = peak(&reader, Duration::from_millis(2500))?;
            let mut external = [(0, 0); 2];
            for (i, launcher) in [false, true].into_iter().enumerate() {
                let source = Source::start(launcher, 32. / 32768.)
                    .map_err(|e| Error::new(E_FAIL, e.to_string()))?;
                peak(&reader, Duration::from_millis(1000))?;
                external[i] = peak(&reader, Duration::from_millis(2500))?;
                println!("source alive={} launcher={launcher}", source.alive());
                drop(source);
                peak(&reader, Duration::from_millis(700))?;
            }
            client.Stop()?;
            Ok((muted, audible, reported, idle, external))
        })()
    };
    s.stop.store(true, Release);
    let _ = player.join();
    let (muted, audible, reported, idle, external) = result?;
    println!("device            {}", s.device.lock().unwrap());
    println!("player error      {:?}", s.error.lock().unwrap());
    println!("frames written    {}", s.frames.load(Relaxed));
    println!("muted    peak {} / frames {} / Windows reports muted={reported}", muted.0, muted.1);
    println!("audible  peak {} / frames {} (sent 32)", audible.0, audible.1);
    println!("idle     peak {}", idle.0);
    println!("child    peak {}", external[0].0);
    println!("launched peak {} (launcher exited)", external[1].0);
    println!("patched entry points without Discord: {}", s.patch_seen.load(Relaxed));
    let pass = reported && muted.0 <= 1 && audible.0 >= 8 && !s.patch_seen.load(Relaxed);
    println!("{}", if pass { "PASS" } else { "FAIL" });
    Ok(pass)
}
