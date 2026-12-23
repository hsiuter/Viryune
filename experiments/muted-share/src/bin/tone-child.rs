#![windows_subsystem = "windows"]
//! Stands in for a game: a different executable that plays an audible tone.
//! `--launcher` starts a second copy and exits, like many game launchers do.
#[allow(dead_code)]
#[path = "../audio.rs"]
mod audio;
use std::{io::Read, process::*, sync::atomic::Ordering::*, thread};

static STATE: audio::State = audio::State::new();

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let level: f32 = args.get(1).and_then(|v| v.parse::<f32>().ok()).unwrap_or(0.).clamp(0., 0.1);
    if args.iter().any(|a| a == "--launcher") {
        let ok = std::env::current_exe()
            .and_then(|exe| Command::new(exe).arg(level.to_string()).stdin(Stdio::inherit()).spawn());
        exit(ok.is_err() as i32);
    }
    STATE.want_mute.store(false, Release);
    // The test window holds the other end of this pipe. Stop as soon as it goes away.
    thread::spawn(|| {
        let _ = std::io::stdin().read(&mut [0u8]);
        STATE.stop.store(true, Release);
    });
    audio::play(&STATE, level);
}
