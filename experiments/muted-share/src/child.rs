//! Starts tone-child.exe, directly or through a launcher that exits.
use std::{
    io,
    process::{Child, ChildStdin, Command, Stdio},
    sync::Mutex,
};

pub struct Source {
    pub launcher: bool,
    process: Mutex<Child>,
    // Closing this pipe tells whichever process plays the tone to stop.
    _pipe: ChildStdin,
}
impl Source {
    pub fn start(launcher: bool, level: f32) -> io::Result<Self> {
        let exe = std::env::current_exe()?.with_file_name("tone-child.exe");
        let mut command = Command::new(exe);
        command.arg(level.to_string()).stdin(Stdio::piped());
        if launcher {
            command.arg("--launcher");
        }
        let mut process = command.spawn()?;
        let _pipe = process.stdin.take().ok_or(io::ErrorKind::BrokenPipe)?;
        Ok(Self { launcher, process: Mutex::new(process), _pipe })
    }
    /// The launcher is expected to exit cleanly while its game keeps playing.
    pub fn alive(&self) -> bool {
        match self.process.lock().unwrap().try_wait() {
            Ok(None) => true,
            Ok(Some(status)) => self.launcher && status.success(),
            Err(_) => false,
        }
    }
}
