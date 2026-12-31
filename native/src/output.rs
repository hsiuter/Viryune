//! Windows-only standalone output. No screen-wide capture fallback.
use crate::{audio, spout};
use std::{
    io::{self, Write},
    thread,
    time::{Duration, Instant},
};
use windows::{
    core::*,
    Graphics::{
        Capture::*,
        DirectX::{Direct3D11::IDirect3DDevice, DirectXPixelFormat},
        SizeInt32,
    },
    Win32::{
        Foundation::*,
        Graphics::{
            Direct2D::{Common::*, *},
            Direct3D11::*,
            DirectWrite::*,
            Dxgi::{Common::*, *},
        },
        System::{
            LibraryLoader::GetModuleHandleW,
            WinRT::{Direct3D11::*, Graphics::Capture::*, *},
        },
        UI::{HiDpi::*, Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
    },
};
use windows_numerics::Matrix3x2;
mod filter;
mod follow;
pub mod panel;
mod profiles;
mod resources;
// Layout coordinates stay in 720p logical units across profiles and display DPIs.
const W: u32 = 1280;
const H: u32 = 720;
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
struct Mode {
    height: u32,
    fps: u32,
}
impl Default for Mode {
    fn default() -> Self {
        Self { height: H, fps: 30 }
    }
}
impl Mode {
    fn valid(self) -> bool {
        matches!(self.height, 720 | 1080 | 1440) && matches!(self.fps, 30 | 60)
    }
    fn parse(height: &str, fps: &str) -> std::result::Result<Self, String> {
        let mode = Self {
            height: height.parse().unwrap_or_default(),
            fps: fps.parse().unwrap_or_default(),
        };
        if mode.valid() {
            Ok(mode)
        } else {
            Err("請選擇 720p、1080p 或 1440p，搭配 30 或 60 FPS".into())
        }
    }
    fn width(self) -> u32 {
        self.height * 16 / 9
    }
    fn factor(self) -> f32 {
        self.height as f32 / H as f32
    }
    fn period(self) -> Duration {
        Duration::from_secs_f64(1. / self.fps as f64)
    }
}
struct FrameClock {
    next: Instant,
    period: Duration,
    start: Option<Instant>,
    frames: u32,
    rate: f32,
}
impl FrameClock {
    fn new(mode: Mode) -> Self {
        let now = Instant::now();
        Self {
            next: now,
            start: None,
            period: mode.period(),
            frames: 0,
            rate: 0.,
        }
    }
    fn presented(&mut self) {
        let now = Instant::now();
        let Some(start) = self.start else {
            self.start = Some(now);
            return;
        };
        self.frames += 1;
        let elapsed = now.duration_since(start);
        if elapsed >= Duration::from_secs(1) {
            self.rate = self.frames as f32 / elapsed.as_secs_f32();
            self.frames = 0;
            self.start = Some(now);
        }
    }
    fn wait(&mut self) {
        self.next += self.period;
        let now = Instant::now();
        if now.saturating_duration_since(self.next) >= self.period {
            self.next = now
        }
        thread::sleep(self.next.saturating_duration_since(now));
    }
}
const BGRA: DXGI_FORMAT = DXGI_FORMAT_B8G8R8A8_UNORM;
const PIXEL: DirectXPixelFormat = DirectXPixelFormat::B8G8R8A8UIntNormalized;
fn fail(s: &str) -> Error {
    Error::new(E_FAIL, s)
}
fn ask(prompt: &str) -> String {
    print!("{prompt} ");
    let _ = io::stdout().flush();
    let mut s = String::new();
    let _ = io::stdin().read_line(&mut s);
    s.trim().to_owned()
}
unsafe extern "system" fn list(h: HWND, param: LPARAM) -> BOOL {
    let mut pid = 0;
    GetWindowThreadProcessId(h, Some(&mut pid));
    if IsWindowVisible(h).as_bool() && pid != std::process::id() {
        let mut text = [0u16; 512];
        let n = GetWindowTextW(h, &mut text);
        if n > 0 {
            let rows = &mut *(param.0 as *mut Vec<(HWND, u32, String)>);
            rows.push((h, pid, String::from_utf16_lossy(&text[..n as usize])))
        }
    }
    TRUE
}
fn choose() -> Result<(HWND, u32, String)> {
    loop {
        let mut rows: Vec<(HWND, u32, String)> = Vec::new();
        unsafe { EnumWindows(Some(list), LPARAM(std::ptr::addr_of_mut!(rows) as isize))? }
        for (i, (_, pid, title)) in rows.iter().enumerate() {
            println!(
                " {:2}   PID {:6}   {}",
                i + 1,
                pid,
                title.replace(char::is_control, " ")
            )
        }
        let s = ask("輸入遊戲視窗左側編號（非 PID），0 僅預覽角色，R 更新，Enter 取消");
        if s == "0" {
            return Ok((HWND::default(), 0, "僅預覽角色".into()));
        }
        if s.is_empty() {
            return Err(fail("已取消"));
        }
        if let Some(row) = s
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|n| rows.get(n))
        {
            return Ok(row.clone());
        }
    }
}
struct Window(HWND);
impl Drop for Window {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(self.0);
        }
    }
}
unsafe fn window(title: &str, show: bool, mode: Mode) -> Result<Window> {
    let class = w!("ViryuneNativeWindow");
    let instance: HINSTANCE = GetModuleHandleW(None)?.into();
    let wc = WNDCLASSW {
        hInstance: instance,
        lpszClassName: class,
        lpfnWndProc: Some(proc),
        hCursor: LoadCursorW(None, IDC_ARROW)?,
        ..Default::default()
    };
    RegisterClassW(&wc);
    let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX;
    let mut rect = RECT {
        right: mode.width() as i32,
        bottom: mode.height as i32,
        ..Default::default()
    };
    AdjustWindowRect(&mut rect, style, false)?;
    let hwnd = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        class,
        &HSTRING::from(title),
        style,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        rect.right - rect.left,
        rect.bottom - rect.top,
        None,
        None,
        Some(instance),
        None,
    )?;
    let window = Window(hwnd);
    let mut desired = RECT {
        right: mode.width() as i32,
        bottom: mode.height as i32,
        ..Default::default()
    };
    AdjustWindowRectExForDpi(
        &mut desired,
        style,
        false,
        WINDOW_EX_STYLE::default(),
        GetDpiForWindow(hwnd),
    )?;
    SetWindowPos(
        hwnd,
        None,
        0,
        0,
        desired.right - desired.left,
        desired.bottom - desired.top,
        SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE,
    )?;
    if show {
        let _ = ShowWindow(hwnd, SW_SHOW);
    }
    Ok(window)
}
struct Game {
    device: IDirect3DDevice,
    pool: Direct3D11CaptureFramePool,
    session: GraphicsCaptureSession,
    size: SizeInt32,
    texture: Option<ID3D11Texture2D>,
    bitmap: Option<ID2D1Bitmap1>,
}
impl Drop for Game {
    fn drop(&mut self) {
        let _ = self.session.Close();
        let _ = self.pool.Close();
    }
}
impl Game {
    unsafe fn new(hwnd: HWND, dx: &IDXGIDevice) -> Result<Self> {
        let interop: IGraphicsCaptureItemInterop =
            factory::<GraphicsCaptureItem, IGraphicsCaptureItemInterop>()?;
        let item: GraphicsCaptureItem = interop.CreateForWindow(hwnd)?;
        let device: IDirect3DDevice = CreateDirect3D11DeviceFromDXGIDevice(dx)?.cast()?;
        let size = item.Size()?;
        let pool = Direct3D11CaptureFramePool::CreateFreeThreaded(&device, PIXEL, 2, size)?;
        let session = pool.CreateCaptureSession(&item)?;
        session.StartCapture()?;
        Ok(Self {
            device,
            pool,
            session,
            size,
            texture: None,
            bitmap: None,
        })
    }
    unsafe fn advance(&mut self, g: &Graphics) -> Result<bool> {
        let frame = match self.pool.TryGetNextFrame() {
            Ok(f) => f,
            // WinRT returns a null interface when there is no new frame.
            Err(e) if e.code() == S_OK => return Ok(false),
            Err(e) => return Err(e),
        };
        let size = frame.ContentSize()?;
        if size != self.size {
            frame.Close()?;
            if size.Width > 0 && size.Height > 0 {
                self.pool.Recreate(&self.device, PIXEL, 2, size)?;
                self.size = size;
                self.texture = None;
                self.bitmap = None;
            }
            return Ok(false);
        }
        let src: ID3D11Texture2D = frame
            .Surface()?
            .cast::<IDirect3DDxgiInterfaceAccess>()?
            .GetInterface()?;
        if self.texture.is_none() {
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            src.GetDesc(&mut desc);
            desc.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
            desc.MiscFlags = 0;
            g.dev
                .CreateTexture2D(&desc, None, Some(&mut self.texture))?;
            self.bitmap = Some(g.bitmap(self.texture.as_ref().unwrap(), false)?);
        }
        g.ctx.CopyResource(self.texture.as_ref().unwrap(), &src);
        frame.Close()?;
        Ok(true)
    }
}
struct Graphics {
    dev: ID3D11Device,
    ctx: ID3D11DeviceContext,
    dx: IDXGIDevice,
    dc: ID2D1DeviceContext,
    swap: IDXGISwapChain1,
    text: IDWriteTextFormat,
    ink: ID2D1SolidColorBrush,
}
impl Graphics {
    unsafe fn new(hwnd: HWND, mode: Mode) -> Result<Self> {
        let (dev, ctx) = spout::device()?;
        let _ = dev
            .cast::<ID3D11Multithread>()?
            .SetMultithreadProtected(true);
        let dx: IDXGIDevice = dev.cast()?;
        let factory: IDXGIFactory2 = dx.GetAdapter()?.GetParent()?;
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: mode.width(),
            Height: mode.height,
            Format: BGRA,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_IGNORE,
            ..Default::default()
        };
        let swap = factory.CreateSwapChainForHwnd(&dev, hwnd, &desc, None, None)?;
        factory.MakeWindowAssociation(hwnd, DXGI_MWA_NO_ALT_ENTER)?;
        let dc =
            D2D1CreateDevice(&dx, None)?.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)?;
        let target: IDXGISurface = swap.GetBuffer(0)?;
        let bmp = dc.CreateBitmapFromDxgiSurface(
            &target,
            Some(&D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: BGRA,
                    alphaMode: D2D1_ALPHA_MODE_IGNORE,
                },
                dpiX: 96.,
                dpiY: 96.,
                bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                ..Default::default()
            }),
        )?;
        dc.SetTarget(&bmp);
        // Render vectors and source textures directly to full-resolution pixels.
        let dpi = 96. * mode.factor();
        dc.SetDpi(dpi, dpi);
        let fonts: IDWriteFactory = DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED)?;
        let text = fonts.CreateTextFormat(
            w!("Microsoft JhengHei UI"),
            None,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            26.,
            w!("zh-TW"),
        )?;
        text.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_CENTER)?;
        text.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
        let ink = dc.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.71,
                g: 0.76,
                b: 0.85,
                a: 1.,
            },
            None,
        )?;
        Ok(Self {
            dev,
            ctx,
            dx,
            dc,
            swap,
            text,
            ink,
        })
    }
    unsafe fn bitmap(&self, tex: &ID3D11Texture2D, alpha: bool) -> Result<ID2D1Bitmap1> {
        let surface: IDXGISurface = tex.cast()?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut desc);
        self.dc.CreateBitmapFromDxgiSurface(
            &surface,
            Some(&D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: desc.Format,
                    alphaMode: if alpha {
                        D2D1_ALPHA_MODE_PREMULTIPLIED
                    } else {
                        D2D1_ALPHA_MODE_IGNORE
                    },
                },
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            }),
        )
    }
    unsafe fn draw(
        &self,
        game: Option<&ID2D1Bitmap1>,
        avatar: Option<&ID2D1Bitmap1>,
        layout: &Layout,
        waiting: bool,
    ) -> Result<()> {
        self.dc.BeginDraw();
        self.dc.Clear(Some(&D2D1_COLOR_F {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 1.,
        }));
        if let Some(image) = game {
            let s = image.GetSize();
            let scale = (W as f32 / s.width).min(H as f32 / s.height);
            let x = (W as f32 - s.width * scale) * 0.5;
            let y = (H as f32 - s.height * scale) * 0.5;
            self.dc.DrawBitmap(
                image,
                Some(&D2D_RECT_F {
                    left: x,
                    top: y,
                    right: W as f32 - x,
                    bottom: H as f32 - y,
                }),
                1.,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
        if waiting && game.is_none() {
            let words: Vec<u16> = "等待遊戲畫面\nWaiting for the game".encode_utf16().collect();
            self.dc.DrawText(
                &words,
                &self.text,
                &D2D_RECT_F {
                    left: 0.,
                    top: 0.,
                    right: W as f32,
                    bottom: H as f32,
                },
                &self.ink,
                D2D1_DRAW_TEXT_OPTIONS_NONE,
                DWRITE_MEASURING_MODE_NATURAL,
            );
        }
        if let Some(image) = avatar.filter(|_| !layout.hidden) {
            let s = image.GetSize();
            let height = H as f32 * layout.scale;
            let width = height * s.width / s.height;
            let (x, y) = (layout.x, layout.y);
            self.dc.SetTransform(&Matrix3x2 {
                M11: if layout.mirror { -1. } else { 1. },
                M22: if layout.flip { -1. } else { 1. },
                M31: x,
                M32: y,
                ..Default::default()
            });
            self.dc.DrawBitmap(
                image,
                Some(&D2D_RECT_F {
                    left: -width / 2.,
                    top: -height / 2.,
                    right: width / 2.,
                    bottom: height / 2.,
                }),
                1.,
                D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
            self.dc.SetTransform(&Matrix3x2 {
                M11: 1.,
                M22: 1.,
                ..Default::default()
            });
        }
        self.dc.EndDraw(None, None)
    }
}
#[derive(Clone)]
struct Layout {
    x: f32,
    y: f32,
    scale: f32,
    mirror: bool,
    flip: bool,
    hidden: bool,
    chroma: filter::Chroma,
    /// Keep the output open and show the game again when its window is replaced.
    follow: bool,
}
impl Default for Layout {
    fn default() -> Self {
        Self {
            x: 1060.,
            y: 500.,
            scale: 0.62,
            mirror: false,
            flip: false,
            hidden: false,
            chroma: Default::default(),
            follow: true,
        }
    }
}
unsafe extern "system" fn proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_GETMINMAXINFO {
        // A 1440p client plus its caption can exceed the desktop tracking limit.
        let limits = &mut *(l.0 as *mut MINMAXINFO);
        limits.ptMaxTrackSize.x = limits.ptMaxTrackSize.x.max(4096);
        limits.ptMaxTrackSize.y = limits.ptMaxTrackSize.y.max(2160);
        return LRESULT(0);
    }
    DefWindowProcW(h, m, w, l)
}
fn point(l: LPARAM) -> (f32, f32) {
    (l.0 as i16 as f32, (l.0 >> 16) as i16 as f32)
}
#[derive(Default)]
struct Sound {
    panel: bool,
    meter: (u32, u32, u32, u32),
    fault: String,
    ready: bool,
    session: Option<audio::Session>,
    probe: Option<audio::Session>,
    gain: u32,
    muted: bool,
    relay: bool,
    last: Option<Instant>,
    /// Relay device and whether an unknown route was confirmed. Used again for the next window.
    plan: Option<(String, bool)>,
    /// The relay stopped for a reason that needs the user, so a new window must not restart it.
    halted: bool,
}
fn db(peak: u32) -> String {
    if peak == 0 {
        "靜音".into()
    } else {
        format!("{:.1} dBFS", 20.0 * (peak as f32 / 32768.0).log10())
    }
}
fn list_routes() -> Result<Vec<audio::Route>> {
    let routes = audio::routes()?;
    for (i, r) in routes.iter().enumerate() {
        if let Some(ep) = &r.lab {
            println!(
                "Viryune Audio Lab | mix {:?} | PCM16 48 kHz stereo: {}",
                ep.mix, ep.shared
            );
        }
        let state = match r.reason {
            Some(reason) => reason,
            None if r.kind.muted() => "閒置 · 轉送時靜音",
            None => "閒置",
        };
        println!("{:2}  [{state}] {}", i + 1, r.name);
    }
    Ok(routes)
}
impl Sound {
    fn choose(pid: u32) -> Result<Self> {
        println!("\n遊戲音訊  /  PID {pid}  /  48 kHz 雙聲道");
        println!(
            "建議選 [閒置 · 轉送時靜音] 的內建音效，輸出期間該裝置會靜音，結束後還原。\n使用虛擬通道時，請確認未送回耳機、喇叭或麥克風。"
        );
        loop {
            let routes = list_routes()?;
            let input = ask("輸入轉送裝置編號，Enter 只看音量，0 關閉音訊，R 更新");
            if input == "0" {
                return Ok(Self::default());
            }
            let mut confirmed_unknown = false;
            let endpoint = if input.is_empty() {
                String::new()
            } else {
                let Some(route) = input
                    .parse::<usize>()
                    .ok()
                    .and_then(|n| n.checked_sub(1))
                    .and_then(|i| routes.get(i))
                else {
                    continue;
                };
                if route.unknown {
                    println!(
                        "無法檢查 {} 是否使用中。僅在確認通道閒置且沒有回送時繼續。",
                        route.name
                    );
                    if !ask("輸入 YES 確認，其他輸入返回").eq_ignore_ascii_case("yes") {
                        continue;
                    }
                    confirmed_unknown = true;
                } else if let Some(reason) = route.reason {
                    println!("已排除：{reason}。請改選其他通道。");
                    continue;
                }
                println!("轉送至 {}，初始音量 80%。", route.name);
                route.endpoint.clone()
            };
            let relay = !endpoint.is_empty();
            if !relay {
                println!("只看音量，Discord 不會從本程式收到遊戲聲音。")
            }
            let session = audio::Session::live(pid, endpoint, 80, confirmed_unknown)?;
            return Ok(Self {
                session: Some(session),
                probe: if relay {
                    audio::Session::probe().ok()
                } else {
                    None
                },
                gain: 80,
                relay,
                ..Default::default()
            });
        }
    }
    /// Releases the relay device while there is no game to hear.
    fn leave(&mut self) {
        self.session = None;
        self.ready = false;
        self.meter = Default::default();
        if !self.halted {
            self.relay = false;
            self.fault.clear();
        }
    }
    fn enter(&mut self, pid: u32) {
        let Some((endpoint, confirmed)) = self.plan.clone().filter(|_| !self.halted) else {
            return;
        };
        let relay = !endpoint.is_empty();
        match audio::Session::live(pid, endpoint, self.effective(), confirmed) {
            Ok(session) => {
                self.session = Some(session);
                self.relay = relay;
                if relay && self.probe.is_none() {
                    self.probe = audio::Session::probe().ok()
                }
            }
            Err(e) => self.fault = e.to_string(),
        }
        self.last = None;
    }
    fn effective(&self) -> u32 {
        if self.muted {
            0
        } else {
            self.gain
        }
    }
    fn key(&mut self, key: usize) {
        if !self.relay {
            return;
        }
        match key {
            65 => self.muted = !self.muted,
            187 | 107 => self.gain = (self.gain + 5).min(100),
            189 | 109 => self.gain = self.gain.saturating_sub(5),
            _ => return,
        }
        if let Some(session) = &self.session {
            session.set_gain(self.effective())
        }
        self.last = None;
    }
    fn tick(&mut self) {
        let Some(session) = &self.session else { return };
        if self
            .last
            .is_some_and(|t| t.elapsed() < Duration::from_millis(200))
        {
            return;
        }
        self.last = Some(Instant::now());
        match session.poll(self.effective()) {
            Err(e) => {
                eprintln!("\n音訊停止，保留畫面：{e}");
                self.halted = !e.contains(audio::ENDED);
                self.fault = e;
                self.ready = false;
                self.meter = Default::default();
                self.session = None;
                self.probe = None;
                self.relay = false;
            }
            Ok((false, _, _)) => {
                self.ready = false;
                self.meter = Default::default();
                self.fault = session.retry_notice();
                if !self.panel {
                    print!("\r正在連接 WASAPI…")
                }
            }
            Ok((true, peak, dropped)) => {
                self.fault.clear();
                self.ready = true;
                let (out, frames) = session.output_stats();
                self.meter = (peak, out, 0, dropped);
                let status = if self.relay {
                    let check = match self.probe.as_ref().map(|p| p.poll(100)) {
                        Some(Ok((true, value, _))) => {
                            self.meter.2 = value;
                            db(value)
                        }
                        Some(Ok(_)) => "啟動中".to_owned(),
                        _ => "未取得".to_owned(),
                    };
                    let label = if self.muted {
                        "靜音"
                    } else if frames == 0 {
                        "等待封包"
                    } else {
                        "轉送"
                    };
                    format!(
                        "{label} {}%  寫入 {}  程式回讀 {check}  略過 {dropped}",
                        self.effective(),
                        db(out)
                    )
                } else {
                    "只看音量".into()
                };
                if !self.panel {
                    print!("\r遊戲 {}   {status}                 ", db(peak));
                }
            }
        }
        let _ = io::stdout().flush();
    }
}
unsafe fn pump(
    hwnd: HWND,
    layout: &mut Layout,
    drag: &mut Option<(f32, f32)>,
    sound: &mut Sound,
) -> bool {
    let mut msg = MSG::default();
    while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
        if msg.hwnd == hwnd {
            let (mut x, mut y) = point(msg.lParam);
            if matches!(msg.message, WM_MOUSEMOVE | WM_LBUTTONDOWN) {
                let mut client = RECT::default();
                if GetClientRect(hwnd, &mut client).is_ok() && client.right > 0 && client.bottom > 0
                {
                    x *= W as f32 / client.right as f32;
                    y *= H as f32 / client.bottom as f32;
                }
            }
            match msg.message {
                WM_LBUTTONDOWN => {
                    let _ = SetCapture(hwnd);
                    *drag = Some((x - layout.x, y - layout.y))
                }
                WM_LBUTTONUP => {
                    let _ = ReleaseCapture();
                    *drag = None
                }
                WM_MOUSEMOVE if GetCapture() == hwnd => {
                    if let Some((dx, dy)) = *drag {
                        layout.x = (x - dx).clamp(-640., 1920.);
                        layout.y = (y - dy).clamp(-360., 1080.)
                    }
                }
                WM_MOUSEWHEEL => {
                    let steps = (msg.wParam.0 >> 16) as i16 as f32 / 120.;
                    layout.scale = (layout.scale * 1.1f32.powf(steps)).clamp(0.05, 4.)
                }
                WM_KEYDOWN if msg.lParam.0 & (1 << 30) == 0 => match msg.wParam.0 {
                    27 => return false,
                    77 => layout.mirror = !layout.mirror,
                    70 => layout.flip = !layout.flip,
                    72 => layout.hidden = !layout.hidden,
                    82 => *layout = Layout::default(),
                    k => sound.key(k),
                },
                _ => {}
            }
        }
        let _ = DispatchMessageW(&msg);
    }
    IsWindow(Some(hwnd)).as_bool()
}
unsafe fn stream(source: HWND, pid: u32, sender: String, smoke: bool, mode: Mode) -> Result<()> {
    let sound = if pid == 0 || smoke {
        Sound::default()
    } else {
        Sound::choose(pid).unwrap_or_else(|e| {
            eprintln!("音訊無法開啟，僅輸出畫面：{e}");
            Sound::default()
        })
    };
    render(source, pid, sender, smoke, sound, None, mode)
}
unsafe fn window_title(h: HWND) -> String {
    let mut text = [0; 512];
    let n = GetWindowTextW(h, &mut text);
    String::from_utf16_lossy(&text[..n as usize])
}
unsafe fn render(
    source: HWND,
    pid: u32,
    sender: String,
    smoke: bool,
    mut sound: Sound,
    control: Option<panel::Link>,
    mode: Mode,
) -> Result<()> {
    let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    let output = window("Viryune Output", !smoke, mode)?;
    let g = Graphics::new(output.0, mode)?;
    let title = window_title(source);
    let mut follower = follow::Follower::new(pid, &title);
    let mut shown = (pid != 0).then_some((source, pid, title));
    let mut pictured = false;
    let mut game = if pid == 0 {
        None
    } else {
        Some(
            Game::new(source, &g.dx)
                .map_err(|e| Error::new(e.code(), format!("Windows Graphics Capture：{e}")))?,
        )
    };
    let mut receiver = None;
    let mut avatar: Option<filter::Filter> = None;
    let mut next = Instant::now();
    let start = next;
    let mut layout = control.as_ref().map(|c| c.layout()).unwrap_or_default();
    let mut drag = None;
    let mut count = 0;
    let mut waiting = false;
    let mut warned = false;
    let mut clock = FrameClock::new(mode);
    loop {
        let open = pump(output.0, &mut layout, &mut drag, &mut sound);
        if let Some(link) = &control {
            let running = link.apply(&mut layout, &mut sound);
            link.remember(&layout, &sound);
            if !running {
                break;
            }
        }
        if !open {
            break;
        }
        sound.tick();
        let tick = Instant::now();
        if pid != 0 {
            let gone = shown.as_ref().is_some_and(|(window, owner, _)| {
                let mut current = 0;
                GetWindowThreadProcessId(*window, Some(&mut current)) == 0 || current != *owner
            });
            let follows = layout.follow && follower.able();
            if !follows && (gone || shown.is_none()) {
                break;
            }
            let mut lost = gone;
            let mut found = None;
            if follows && !gone {
                match follower.step(shown.as_ref().map(|s| s.0 .0 as usize)) {
                    follow::Step::Stay => {}
                    follow::Step::Lost => lost = true,
                    follow::Step::Switch(next) => found = Some(next),
                }
            }
            if lost {
                game = None;
                shown = None;
                pictured = false;
                sound.leave();
            }
            if let Some(next) = found {
                let window = HWND(next.hwnd as _);
                // The window may close again at this moment. The next scan looks once more.
                if let Ok(source) = Game::new(window, &g.dx) {
                    game = Some(source);
                    shown = Some((window, next.pid, next.title));
                    pictured = false;
                    sound.leave();
                    sound.enter(next.pid);
                }
            }
        }
        if let Some(game) = game.as_mut() {
            if game.advance(&g)? {
                pictured = true;
                count += 1
            }
            if count == 0 && tick.duration_since(start) > Duration::from_secs(6) {
                return Err(fail(
                    "沒有收到遊戲畫面。請確認來源未最小化，並改用無邊框視窗模式。",
                ));
            }
        }
        if !sender.is_empty() && !layout.hidden {
            if receiver.is_none() && tick >= next {
                match spout::Receiver::gpu(&sender, &g.dev, &g.ctx) {
                    Ok(r) => {
                        receiver = Some(r);
                        waiting = false;
                        println!("Spout2 已連接：{sender}")
                    }
                    Err(e) => {
                        if !waiting {
                            println!("等待 Spout2（{sender}）：{e}");
                            waiting = true
                        }
                        next = tick + Duration::from_secs(1)
                    }
                }
            }
            if let Some(r) = receiver.as_mut() {
                match r.update_gpu() {
                    Ok(Some(t)) => {
                        if avatar.is_none() {
                            avatar = Some(filter::Filter::new(&g, t)?)
                        }
                        if let Some(filter) = &avatar {
                            filter.apply(&g, &layout.chroma)
                        }
                    }
                    Ok(None) => {}
                    Err(e) => {
                        println!("角色來源中斷，正在重連：{e}");
                        avatar = None;
                        receiver = None;
                        next = tick + Duration::from_millis(500)
                    }
                }
            }
        }
        if pid != 0 && !warned && IsIconic(source).as_bool() {
            println!("遊戲已最小化，畫面可能暫停。");
            warned = true
        }
        g.draw(
            game.as_ref().and_then(|game| game.bitmap.as_ref()),
            avatar.as_ref().map(|filter| &filter.bitmap),
            &layout,
            pid != 0,
        )?;
        g.swap.Present(0, DXGI_PRESENT(0)).ok()?;
        clock.presented();
        if let Some(link) = &control {
            link.report(
                &layout,
                &sound,
                avatar.is_some(),
                pid == 0 || count > 0,
                clock.rate,
                shown.as_ref().map_or("", |s| &s.2),
                pictured,
            );
        }
        if smoke && count > 0 {
            println!("WGC + GPU + swap chain OK");
            return Ok(());
        }
        clock.wait();
    }
    if smoke {
        return Err(fail("測試視窗提前關閉"));
    }
    Ok(())
}
unsafe fn run(smoke: bool) -> Result<()> {
    let arg = |key: &str, default: &str| {
        std::env::args()
            .find_map(|v| v.strip_prefix(key).map(str::to_owned))
            .unwrap_or_else(|| default.to_owned())
    };
    let mode = Mode::parse(&arg("--height=", "720"), &arg("--fps=", "30")).map_err(|e| fail(&e))?;
    let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    RoInitialize(RO_INIT_MULTITHREADED)?;
    if smoke {
        let source = window("Viryune GPU test", true, mode)?;
        return stream(source.0, std::process::id(), String::new(), true, mode);
    }
    println!(
        "Viryune Studio   /   {}p  ·  {} FPS   /   遊戲視窗",
        mode.height, mode.fps
    );
    let (hwnd, pid, title) = choose()?;
    println!("已選擇 {title}");
    let senders = spout::senders();
    for (i, name) in senders.iter().enumerate() {
        println!("  {}   {name}", i + 1)
    }
    let input = ask("Spout2 編號或名稱（Enter 使用 VTubeStudioSpout，0 僅遊戲）");
    let sender = match input.as_str() {
        "" => "VTubeStudioSpout".to_owned(),
        "0" if pid == 0 => return Err(fail("請至少選擇一個來源")),
        "0" => String::new(),
        _ => {
            if let Ok(n) = input.parse::<usize>() {
                senders
                    .get(n.saturating_sub(1))
                    .ok_or_else(|| fail("無效編號"))?
                    .clone()
            } else {
                input
            }
        }
    };
    println!("Discord 請分享 Viryune Output 並開啟聲音。A 切換轉送靜音，+ / - 調整轉送音量。\n拖曳移動角色，滾輪縮放。M 水平翻轉，F 上下翻轉，H 隱藏或顯示，R 重設，Esc 結束。");
    stream(hwnd, pid, sender, false, mode)
}
pub fn cli() {
    if std::env::args().any(|s| s == "--routes") {
        if let Err(e) = list_routes() {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    let smoke = std::env::args().any(|s| s == "--self-test");
    if let Err(e) = unsafe { run(smoke) } {
        eprintln!("Viryune Output：{e}");
        if !smoke {
            ask("按 Enter 關閉");
        }
        std::process::exit(1)
    }
}

#[test]
fn sound_keys_leave_game_and_layout_alone() {
    let mut sound = Sound {
        relay: true,
        gain: 80,
        ..Default::default()
    };
    sound.key(65);
    assert_eq!(sound.effective(), 0);
    sound.key(189);
    sound.key(65);
    assert_eq!(sound.effective(), 75);
    for _ in 0..30 {
        sound.key(187)
    }
    assert_eq!(sound.effective(), 100);
    for _ in 0..30 {
        sound.key(109)
    }
    assert_eq!(sound.effective(), 0);
}
#[test]
fn gpu_blends_premultiplied_alpha() {
    for height in [720, 1080, 1440] {
        for fps in [30, 60] {
            let mode = Mode { height, fps };
            unsafe {
                let _ = RoInitialize(RO_INIT_MULTITHREADED);
                let _ = SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
                let output = window("Viryune test", false, mode).unwrap();
                let mut client = RECT::default();
                GetClientRect(output.0, &mut client).unwrap();
                assert_eq!(
                    (client.right, client.bottom),
                    (mode.width() as i32, height as i32)
                );
                let g = Graphics::new(output.0, mode).unwrap();
                let mut dragged = Layout {
                    x: 640.,
                    y: 360.,
                    ..Default::default()
                };
                for (msg, x, y) in [
                    (WM_LBUTTONDOWN, 640, 360),
                    (WM_MOUSEMOVE, 800, 540),
                    (WM_LBUTTONUP, 800, 540),
                ] {
                    let coords = ((y * height / H) << 16) | (x * height / H);
                    PostMessageW(Some(output.0), msg, WPARAM(0), LPARAM(coords as isize)).unwrap();
                }
                assert!(pump(
                    output.0,
                    &mut dragged,
                    &mut None,
                    &mut Sound::default()
                ));
                assert_eq!((dragged.x, dragged.y), (800., 540.));
                let blue = layer(&g, [255, 0, 0, 255], false, 1, 1);
                let red = layer(&g, [0, 0, 128, 128], true, 1, 1);
                let layout = Layout {
                    x: 800.,
                    y: 540.,
                    scale: 0.25,
                    ..Default::default()
                };
                g.draw(Some(&blue), Some(&red), &layout, false).unwrap();
                let back: ID3D11Texture2D = g.swap.GetBuffer(0).unwrap();
                let mut desc = D3D11_TEXTURE2D_DESC::default();
                back.GetDesc(&mut desc);
                assert_eq!((desc.Width, desc.Height), (mode.width(), height));
                let sample = |x: u32, y: u32| g.read(x * height / H, y * height / H);
                let pixel = sample(800, 540);
                let outside = sample(700, 540);
                let inside = sample(720, 540);
                let bar = sample(120, 360);
                assert_eq!(pixel[..3], [127, 0, 128]);
                assert_eq!(inside, pixel);
                assert_eq!(outside[..3], [255, 0, 0]);
                assert_eq!(bar[..3], [0, 0, 0]);
                g.swap.Present(0, DXGI_PRESENT(0)).ok().unwrap();
            }
        }
    }
}

#[cfg(test)]
impl Graphics {
    /// Reads one drawn pixel as [b, g, r].
    unsafe fn read(&self, x: u32, y: u32) -> [u8; 3] {
        let back: ID3D11Texture2D = self.swap.GetBuffer(0).unwrap();
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        back.GetDesc(&mut desc);
        desc.Usage = D3D11_USAGE_STAGING;
        desc.BindFlags = 0;
        desc.MiscFlags = 0;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        let mut read = None;
        self.dev
            .CreateTexture2D(&desc, None, Some(&mut read))
            .unwrap();
        let read = read.unwrap();
        self.ctx.CopyResource(&read, &back);
        let mut map = D3D11_MAPPED_SUBRESOURCE::default();
        self.ctx
            .Map(&read, 0, D3D11_MAP_READ, 0, Some(&mut map))
            .unwrap();
        let at = (map.RowPitch * y + x * 4) as usize;
        let pixel = map.pData.cast::<u8>().add(at).cast::<[u8; 3]>().read();
        self.ctx.Unmap(&read, 0);
        pixel
    }
}
#[cfg(test)]
fn layer(g: &Graphics, pixel: [u8; 4], alpha: bool, width: u32, height: u32) -> ID2D1Bitmap1 {
    unsafe { g.bitmap(&texture(g, pixel, width, height), alpha).unwrap() }
}
#[cfg(test)]
fn texture(g: &Graphics, pixel: [u8; 4], width: u32, height: u32) -> ID3D11Texture2D {
    unsafe {
        let pixels = vec![pixel; (width * height) as usize];
        let desc = D3D11_TEXTURE2D_DESC {
            Width: width,
            Height: height,
            MipLevels: 1,
            ArraySize: 1,
            Format: BGRA,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
            ..Default::default()
        };
        let data = D3D11_SUBRESOURCE_DATA {
            pSysMem: pixels.as_ptr().cast(),
            SysMemPitch: 4 * width,
            SysMemSlicePitch: 0,
        };
        let mut tex = None;
        g.dev
            .CreateTexture2D(&desc, Some(&data), Some(&mut tex))
            .unwrap();
        tex.unwrap()
    }
}
#[cfg(test)]
mod benchmark;
