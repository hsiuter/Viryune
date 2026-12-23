use super::*;

pub struct Endpoint {
    pub mix: Option<(u32, u16)>,
    pub shared: &'static str,
}

// An INF property is a discovery hint, never proof of driver identity or safe routing.
pub(super) unsafe fn identify(device: &IMMDevice) -> Option<Endpoint> {
    let key = PROPERTYKEY {
        fmtid: GUID::from_u128(0x9d0eaeb3_1034_4272_a4a1_90bd3fb22482),
        pid: 2,
    };
    let value = device
        .OpenPropertyStore(STGM_READ)
        .ok()?
        .GetValue(&key)
        .ok()?;
    let mut text = [0u16; 64];
    PropVariantToString(&value, &mut text).ok()?;
    if !text
        .iter()
        .copied()
        .take_while(|v| *v != 0)
        .eq("Viryune.Audio.Lab.1".encode_utf16())
    {
        return None;
    }
    let mut endpoint = Endpoint {
        mix: None,
        shared: "unknown",
    };
    if let Ok(client) = device.Activate::<IAudioClient>(CLSCTX_ALL, None) {
        if let Ok(format) = client.GetMixFormat() {
            if !format.is_null() {
                endpoint.mix = Some(((*format).nSamplesPerSec, (*format).nChannels));
                CoTaskMemFree(Some(format.cast()));
            }
        }
        let mut closest = std::ptr::null_mut();
        let hr = client.IsFormatSupported(AUDCLNT_SHAREMODE_SHARED, &FORMAT, Some(&mut closest));
        if !closest.is_null() {
            CoTaskMemFree(Some(closest.cast()));
        }
        endpoint.shared = if hr == S_OK {
            "exact"
        } else if hr == S_FALSE {
            "closest"
        } else {
            "unknown"
        };
    }
    Some(endpoint)
}

const BLOCK: usize = 480; // 10 ms, stereo PCM16
const AMPLITUDE: f32 = 512.; // about -36 dBFS
fn fill(samples: &mut [i16], block: usize) {
    samples.fill(0);
    let (channel, cycles) = match block {
        20..=44 => (0, 10.),
        75..=99 => (1, 15.),
        _ => return,
    };
    for (i, frame) in samples.as_chunks_mut::<2>().0.iter_mut().enumerate() {
        let phase = std::f32::consts::TAU * i as f32 / BLOCK as f32;
        frame[channel] = (AMPLITUDE * (cycles * phase).sin()) as i16;
    }
}

// Quadrature detection works with arbitrary WASAPI packet boundaries and phase.
fn amplitude(samples: &[i16], channel: usize, cycles: f32) -> f32 {
    let (mut x, mut y) = (0., 0.);
    for (i, frame) in samples.as_chunks::<2>().0.iter().enumerate() {
        let (s, c) = (std::f32::consts::TAU * cycles * i as f32 / BLOCK as f32).sin_cos();
        x += s * frame[channel] as f32;
        y += c * frame[channel] as f32;
    }
    2. * x.hypot(y) / BLOCK as f32
}

#[derive(Default, Debug)]
struct Score {
    hits: [u32; 2],
    cross: [u32; 2],
    noise: u32,
    previous_outside: [bool; 2],
    pending_edge: [bool; 2],
}
impl Score {
    fn measure(&mut self, block: &[i16], elapsed: u128) {
        let mut valid = [false; 2];
        let mut outside = [false; 2];
        for channel in 0..2 {
            let freq = if channel == 0 { 10. } else { 15. };
            let signal = amplitude(block, channel, freq);
            let leak = amplitude(block, 1 - channel, freq);
            let expected = if channel == 0 { 200..750 } else { 750..1300 };
            if expected.contains(&elapsed) {
                if signal > 12. && signal > leak * 3. {
                    self.hits[channel] += 1;
                    valid[channel] = true;
                }
                if leak > 12. && leak * 3. >= signal {
                    self.cross[channel] += 1;
                }
            } else if signal > 12. || leak > 12. {
                outside[channel] = true;
            }
        }
        // A partially filled 10 ms block can project onto both tone frequencies.
        // Ignore only an isolated off-frequency hit coinciding with the correct tone.
        // If it persists, count the first block retroactively as well.
        for (ch, detected) in outside.into_iter().enumerate() {
            let edge = detected && valid[1 - ch] && !self.previous_outside[ch];
            if detected && !edge {
                self.noise += 1 + u32::from(self.pending_edge[ch]);
            }
            self.pending_edge[ch] = edge;
            self.previous_outside[ch] = detected;
        }
    }
    fn passed(&self) -> bool {
        self.hits.iter().all(|v| *v >= 10) && self.cross == [0, 0] && self.noise <= 2
    }
}

pub fn test_route(
    endpoint: String,
    confirmed_unknown: bool,
) -> std::result::Result<String, String> {
    thread::spawn(move || unsafe {
        let _com = Com::init()?;
        let devices = devices()?;
        let d = devices.GetDevice(&HSTRING::from(&endpoint))?;
        let input = capture(std::process::id())?;
        input.Initialize(
            AUDCLNT_SHAREMODE_SHARED,
            AUDCLNT_STREAMFLAGS_LOOPBACK | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM,
            200000,
            0,
            &FORMAT,
            None,
        )?;
        let reader: IAudioCaptureClient = input.GetService()?;
        let defaults = default_ids(&devices);
        if defaults.is_empty() || defaults.contains(&endpoint) {
            return Err(Error::new(E_FAIL, "無法排除系統預設裝置"));
        }
        match blocked(&d, &defaults) {
            Ok(Some(reason)) => return Err(Error::new(E_FAIL, reason)),
            Err(e) if !confirmed_unknown => return Err(e),
            _ => {}
        }
        // Same mute as a real relay, so a physical output stays silent during the test.
        let quiet = quiet::Quiet::engage(&d, &endpoint)?;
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
        let writer: IAudioRenderClient = client.GetService()?;
        let capacity = client.GetBufferSize()?;
        if capacity < BLOCK as u32 {
            return Err(Error::new(E_FAIL, "音訊緩衝區太小"));
        }
        input.Start()?;
        client.Start()?;
        let start = Instant::now();
        let mut score = Score::default();
        let mut block = 0;
        let mut samples = Vec::with_capacity(4096);
        while start.elapsed() < Duration::from_millis(1400) {
            if let Some(q) = &quiet {
                if !q.held()? {
                    client.Stop()?;
                    return Err(Error::new(E_ABORT, "裝置靜音已被取消，測試中止"));
                }
            }
            let padding = client.GetCurrentPadding()?;
            if block < 120 && padding < 960 && capacity.saturating_sub(padding) >= BLOCK as u32 {
                let ptr = writer.GetBuffer(BLOCK as u32)?;
                fill(
                    std::slice::from_raw_parts_mut(ptr.cast::<i16>(), BLOCK * 2),
                    block,
                );
                writer.ReleaseBuffer(BLOCK as u32, 0)?;
                block += 1;
            }
            if reader.GetNextPacketSize()? > 0 {
                let (mut data, mut n, mut flags) = (std::ptr::null_mut(), 0, 0);
                reader.GetBuffer(&mut data, &mut n, &mut flags, None, None)?;
                if n > 0 {
                    if flags & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || data.is_null() {
                        samples.resize(samples.len() + n as usize * 2, 0);
                    } else {
                        samples.extend_from_slice(std::slice::from_raw_parts(
                            data.cast::<i16>(),
                            n as usize * 2,
                        ));
                    }
                    reader.ReleaseBuffer(n)?;
                    while samples.len() >= BLOCK * 2 {
                        score.measure(&samples[..BLOCK * 2], start.elapsed().as_millis());
                        samples.drain(..BLOCK * 2);
                    }
                }
            }
            thread::sleep(Duration::from_millis(2));
        }
        client.Stop()?;
        input.Stop()?;
        let ok = block == 120 && score.passed();
        Ok(format!(
            "{}\t{}\t{}\t{}\t{}\t{}",
            if ok { "pass" } else { "check" },
            score.hits[0],
            score.hits[1],
            score.cross[0] + score.cross[1],
            block,
            score.noise
        ))
    })
    .join()
    .map_err(|_| "音訊測試執行緒中斷")?
    .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn simulate(effect: fn(&mut [i16])) -> Score {
        let mut score = Score::default();
        for i in 0..120 {
            let mut data = [0; BLOCK * 2];
            fill(&mut data, i);
            effect(&mut data);
            score.measure(&data, (i * 10 + 40) as u128);
        }
        score
    }
    #[test]
    fn split_tone_edges_do_not_trigger_false_noise() {
        let mut stream = vec![0i16; 122 * BLOCK * 2];
        for (i, data) in stream[40..]
            .as_chunks_mut::<{ BLOCK * 2 }>()
            .0
            .iter_mut()
            .enumerate()
        {
            fill(data, i);
        }
        let mut score = Score::default();
        let mut legacy_noise = 0;
        for (i, data) in stream.as_chunks::<{ BLOCK * 2 }>().0.iter().enumerate() {
            let ms = (i * 10 + 40) as u128;
            if (200..750).contains(&ms) && amplitude(data, 0, 15.) > 12.
                || (750..1300).contains(&ms) && amplitude(data, 1, 10.) > 12.
            {
                legacy_noise += 1;
            }
            score.measure(data, ms);
        }
        assert_eq!(score.hits, [26, 26]);
        assert_eq!(score.cross, [0, 0]);
        assert_eq!(legacy_noise, 4);
        assert_eq!(score.noise, 0);
        assert!(score.passed());
    }
    #[test]
    fn sustained_wrong_tone_is_still_rejected() {
        let mut score = simulate(|_| {});
        let mut left = [0; BLOCK * 2];
        let mut right = [0; BLOCK * 2];
        fill(&mut left, 20);
        fill(&mut right, 75);
        for (a, b) in left.iter_mut().zip(right) {
            *a += b
        }
        for t in [310, 320, 330] {
            score.measure(&left, t);
        }
        assert_eq!(score.noise, 3);
        assert!(!score.passed());
    }
    #[test]
    fn stereo_probe_accepts_attenuation() {
        let score = simulate(|b| {
            for v in b {
                *v /= 4;
            }
        });
        assert!(score.passed());
        assert_eq!(score.hits, [25, 25]);
    }
    #[test]
    fn stereo_probe_rejects_silence_swaps_mono_and_missing_channel() {
        assert!(!simulate(|b| b.fill(0)).passed());
        assert!(!simulate(|b| for f in b.as_chunks_mut::<2>().0 {
            f.swap(0, 1)
        })
        .passed());
        assert!(!simulate(|b| for f in b.as_chunks_mut::<2>().0 {
            f[1] = f[0]
        })
        .passed());
        assert!(!simulate(|b| for f in b.as_chunks_mut::<2>().0 {
            f[0] = 0
        })
        .passed());
    }
}
