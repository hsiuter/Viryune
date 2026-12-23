use super::*;

pub(super) unsafe fn muted_client(d: &IMMDevice) -> Result<(IAudioClient, ISimpleAudioVolume)> {
    let client: IAudioClient = d.Activate(CLSCTX_ALL, None)?;
    let guid = GUID::new()?;
    client.Initialize(
        AUDCLNT_SHAREMODE_SHARED,
        AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM
            | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY
            | AUDCLNT_STREAMFLAGS_NOPERSIST,
        800000,
        0,
        &FORMAT,
        Some(&guid),
    )?;
    let volume: ISimpleAudioVolume = client.GetService()?;
    volume.SetMute(true, std::ptr::null())?;
    check_mute(&volume)?;
    Ok((client, volume))
}

pub(super) unsafe fn check_mute(volume: &ISimpleAudioVolume) -> Result<()> {
    if volume.GetMute()?.as_bool() {
        Ok(())
    } else {
        Err(Error::new(E_FAIL, "獨立播放工作階段未靜音，停止轉送"))
    }
}

#[test]
#[ignore = "Requires WASAPI process capture and a default playback device"]
fn muted_probe() -> Result<()> {
    let _com = Com::init()?;
    unsafe {
        let d = devices()?.GetDefaultAudioEndpoint(eRender, eMultimedia)?;
        let (client, vol) = muted_client(&d)?;
        let writer: IAudioRenderClient = client.GetService()?;
        let probe = Session::probe()?;
        for _ in 0..400 {
            if probe.poll(100).map_err(|s| Error::new(E_FAIL, s))?.0 {
                break;
            }
            thread::sleep(Duration::from_millis(20))
        }
        assert!(probe.poll(100).map_err(|s| Error::new(E_FAIL, s))?.0);
        client.Start()?;
        for pulse in [false, true, false, true, false] {
            let mut peak = 0;
            for i in 0..40 {
                check_mute(&vol)?;
                if client.GetBufferSize()? - client.GetCurrentPadding()? >= 480 {
                    let buf =
                        std::slice::from_raw_parts_mut(writer.GetBuffer(480)?.cast::<i16>(), 960);
                    for (j, s) in buf.iter_mut().enumerate() {
                        *s = if pulse {
                            (128. * (std::f32::consts::TAU * (j / 2) as f32 / 48.).sin()) as i16
                        } else {
                            0
                        };
                    }
                    writer.ReleaseBuffer(480, 0)?;
                }
                thread::sleep(Duration::from_millis(10));
                let current = probe.poll(100).map_err(|s| Error::new(E_FAIL, s))?.1;
                if i > 14 {
                    peak = peak.max(current);
                }
            }
            println!("pulse={pulse} readback={peak}");
        }
        client.Stop()?;
    }
    Ok(())
}

#[test]
#[ignore = "Read-only WASAPI endpoint inventory"]
fn relay_inventory() -> Result<()> {
    let _com = Com::init()?;
    unsafe {
        let list = devices()?;
        let defaults = default_ids(&list);
        for (key, name) in outputs_inner()? {
            let d = list.GetDevice(&HSTRING::from(&key))?;
            let mute = d.Activate::<Endpoints::IAudioEndpointVolume>(CLSCTX_ALL, None)
                .and_then(|v| v.GetMute()).map(|m| m.as_bool());
            println!("{name}: idle_nondefault={} muted={mute:?}", matches!(blocked(&d, &defaults),Ok(None)));
        }
    }
    Ok(())
}
