use super::resources::cpu;
use super::*;
use windows::Win32::System::{ProcessStatus::*, Threading::*};

#[test]
#[ignore = "Run separately for process-level measurements"]
fn benchmark_modes() -> Result<()> {
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
        let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        for height in [720, 1080, 1440] {
            for fps in [30, 60] {
                let mode = Mode { height, fps };
                let output = window("Viryune benchmark", false, mode)?;
                let g = Graphics::new(output.0, mode)?;
                let game = layer(&g, [150, 60, 30, 255], false, 2560, 1440);
                let avatar = layer(&g, [100, 30, 120, 128], true, 1280, 720);
                let mut layout = Layout::default();
                let mut clock = FrameClock::new(mode);
                let start = cpu()?;
                let now = Instant::now();
                for i in 0..fps * 2 {
                    layout.x = 800. + i as f32;
                    g.draw(Some(&game), Some(&avatar), &layout, false)?;
                    g.swap.Present(0, DXGI_PRESENT(0)).ok()?;
                    clock.presented();
                    clock.wait();
                }
                let elapsed = now.elapsed().as_secs_f64();
                let load = (cpu()? - start) * 100. / elapsed;
                let mut ram = PROCESS_MEMORY_COUNTERS::default();
                GetProcessMemoryInfo(
                    GetCurrentProcess(),
                    &mut ram,
                    std::mem::size_of_val(&ram) as u32,
                )?;
                let adapter: IDXGIAdapter3 = g.dev.cast::<IDXGIDevice>()?.GetAdapter()?.cast()?;
                let mut memory = DXGI_QUERY_VIDEO_MEMORY_INFO::default();
                adapter.QueryVideoMemoryInfo(0, DXGI_MEMORY_SEGMENT_GROUP_LOCAL, &mut memory)?;
                println!(
                    "{height}p {fps}: {:.2} FPS CPU {:.2}% RAM {} MiB GPU local {} MiB",
                    2. * fps as f64 / elapsed,
                    load,
                    ram.WorkingSetSize >> 20,
                    memory.CurrentUsage >> 20
                );
            }
        }
    }
    Ok(())
}
