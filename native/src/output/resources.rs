use super::*;
use windows::Win32::System::{ProcessStatus::*, Threading::*};
pub(super) unsafe fn cpu() -> Result<f64> {
    let mut t = [FILETIME::default(); 4];
    let [a, b, c, d] = &mut t;
    GetProcessTimes(GetCurrentProcess(), a, b, c, d)?;
    let ticks = |v: FILETIME| ((v.dwHighDateTime as u64) << 32) + v.dwLowDateTime as u64;
    Ok((ticks(*c) + ticks(*d)) as f64 / 1e7)
}

pub(super) fn snapshot() -> Result<String> {
    unsafe {
        let mut ram = PROCESS_MEMORY_COUNTERS::default();
        GetProcessMemoryInfo(
            GetCurrentProcess(),
            &mut ram,
            std::mem::size_of_val(&ram) as u32,
        )?;
        let cores = thread::available_parallelism().map_or(1, |n| n.get());
        Ok(format!("{}\t{}\t{}", cpu()?, ram.WorkingSetSize, cores))
    }
}
