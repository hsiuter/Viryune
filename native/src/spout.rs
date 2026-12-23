//! Spout 2 legacy DX11 shared handles. No sender DLL is loaded in this process.
use std::ffi::CString;
use windows::{
    core::*,
    Win32::{
        Foundation::*,
        Graphics::{Direct3D::D3D_DRIVER_TYPE_HARDWARE, Direct3D11::*, Dxgi::Common::*},
        System::{Memory::*, Threading::*},
    },
};

fn invalid(msg: &str) -> Error {
    Error::new(E_INVALIDARG, msg)
}
fn name_bytes(name: &str) -> Result<CString> {
    if name.is_empty() || name.len() > 255 || name.contains('\\') {
        return Err(invalid("Invalid sender name"));
    }
    CString::new(name).map_err(|_| invalid("Invalid sender name"))
}
struct Owned(HANDLE);
impl Drop for Owned {
    fn drop(&mut self) {
        unsafe {
            let _ = CloseHandle(self.0);
        }
    }
}
fn mapping(name: &str, len: usize) -> Result<Vec<u8>> {
    let key = name_bytes(name)?;
    unsafe {
        let file = Owned(OpenFileMappingA(
            FILE_MAP_READ.0,
            false,
            PCSTR(key.as_ptr().cast()),
        )?);
        let view = MapViewOfFile(file.0, FILE_MAP_READ, 0, 0, len);
        if view.Value.is_null() {
            return Err(Error::from_thread());
        }
        let mut copy = vec![0; len];
        std::ptr::copy_nonoverlapping(view.Value.cast::<u8>(), copy.as_mut_ptr(), len);
        UnmapViewOfFile(view)?;
        Ok(copy)
    }
}
pub fn senders() -> Vec<String> {
    for count in [64, 32, 16, 8, 4, 2, 1] {
        if let Ok(data) = mapping("SpoutSenderNames", 256 * count) {
            return data
                .as_chunks::<256>()
                .0
                .iter()
                .filter_map(|slot| {
                    let end = slot.iter().position(|c| *c == 0)?;
                    let name = std::str::from_utf8(&slot[..end]).ok()?;
                    if name.is_empty() || info(name).is_err() {
                        None
                    } else {
                        Some(name.to_owned())
                    }
                })
                .collect();
        }
    }
    vec![]
}
fn info(name: &str) -> Result<[u32; 3]> {
    let bytes = mapping(name, 280)?;
    let mut header = [0; 3];
    for (dst, src) in header.iter_mut().zip(bytes.as_chunks::<4>().0.iter()) {
        *dst = u32::from_le_bytes(*src)
    }
    if header.contains(&0) {
        return Err(invalid("No DX11 shared texture"));
    }
    Ok(header)
}
pub fn device() -> Result<(ID3D11Device, ID3D11DeviceContext)> {
    let (mut d, mut ctx) = (None, None);
    unsafe {
        D3D11CreateDevice(
            None,
            D3D_DRIVER_TYPE_HARDWARE,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            None,
            D3D11_SDK_VERSION,
            Some(&mut d),
            None,
            Some(&mut ctx),
        )?;
    }
    Ok((d.unwrap(), ctx.unwrap()))
}
struct Lock(Owned);
impl Drop for Lock {
    fn drop(&mut self) {
        unsafe {
            let _ = ReleaseMutex(self.0 .0);
        }
    }
}
fn access(name: &str) -> Result<Option<Lock>> {
    for suffix in ["_SpoutAccessMutex", "_Access_Mutex"] {
        let key = HSTRING::from(format!("{name}{suffix}"));
        unsafe {
            let h = match OpenMutexW(SYNCHRONIZATION_ACCESS_RIGHTS(0x100001), false, &key) {
                Ok(v) => Owned(v),
                Err(e) if e.code() == HRESULT::from_win32(ERROR_FILE_NOT_FOUND.0) => continue,
                Err(e) => return Err(e),
            };
            return match WaitForSingleObject(h.0, 16) {
                WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(Some(Lock(h))),
                WAIT_TIMEOUT => Err(Error::from_hresult(HRESULT::from_win32(ERROR_TIMEOUT.0))),
                _ => Err(Error::from_thread()),
            };
        }
    }
    Ok(None)
}
pub struct Receiver {
    name: String,
    header: [u32; 3],
    ctx: ID3D11DeviceContext,
    texture: ID3D11Texture2D,
    staging: ID3D11Texture2D,
    bgra: bool,
    gpu: bool,
}
impl Receiver {
    pub fn open(name: &str) -> Result<Self> {
        let (dev, ctx) = device()?;
        Self::create(name, &dev, ctx, false)
    }
    pub fn gpu(name: &str, dev: &ID3D11Device, ctx: &ID3D11DeviceContext) -> Result<Self> {
        Self::create(name, dev, ctx.clone(), true)
    }
    fn create(name: &str, dev: &ID3D11Device, ctx: ID3D11DeviceContext, gpu: bool) -> Result<Self> {
        let header = info(name)?;
        let mut tex: Option<ID3D11Texture2D> = None;
        unsafe {
            dev.OpenSharedResource(HANDLE(header[0] as usize as _), &mut tex)?;
            let texture = tex.ok_or_else(|| invalid("No shared texture"))?;
            let mut desc = D3D11_TEXTURE2D_DESC::default();
            texture.GetDesc(&mut desc);
            if desc.Width != header[1]
                || desc.Height != header[2]
                || desc.Width as u64 * desc.Height as u64 > 4096 * 2160
                || desc.MipLevels != 1
                || desc.ArraySize != 1
                || desc.SampleDesc.Count != 1
                || desc.MiscFlags & D3D11_RESOURCE_MISC_SHARED_KEYEDMUTEX.0 as u32 != 0
            {
                return Err(invalid("Unsupported texture layout or size"));
            }
            let bgra = match desc.Format {
                DXGI_FORMAT_B8G8R8A8_UNORM
                | DXGI_FORMAT_B8G8R8A8_UNORM_SRGB
                | DXGI_FORMAT_B8G8R8A8_TYPELESS => true,
                DXGI_FORMAT_R8G8B8A8_UNORM
                | DXGI_FORMAT_R8G8B8A8_UNORM_SRGB
                | DXGI_FORMAT_R8G8B8A8_TYPELESS => false,
                _ => return Err(invalid("Expected 8-bit RGBA or BGRA with alpha")),
            };
            desc.BindFlags = 0;
            desc.MiscFlags = 0;
            desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
            desc.Usage = D3D11_USAGE_STAGING;
            if gpu {
                desc.Usage = D3D11_USAGE_DEFAULT;
                desc.BindFlags = D3D11_BIND_SHADER_RESOURCE.0 as u32;
                desc.CPUAccessFlags = 0;
                desc.Format = if bgra {
                    DXGI_FORMAT_B8G8R8A8_UNORM
                } else {
                    DXGI_FORMAT_R8G8B8A8_UNORM
                };
            }
            let mut staging = None;
            dev.CreateTexture2D(&desc, None, Some(&mut staging))?;
            Ok(Self {
                name: name.to_owned(),
                header,
                ctx,
                texture,
                staging: staging.unwrap(),
                bgra,
                gpu,
            })
        }
    }
    pub fn update_gpu(&mut self) -> Result<Option<&ID3D11Texture2D>> {
        if !self.gpu {
            return Err(invalid("Expected GPU receiver"));
        }
        let _lock = match access(&self.name) {
            Err(e) if e.code() == HRESULT::from_win32(ERROR_TIMEOUT.0) => return Ok(None),
            v => v?,
        };
        if info(&self.name)? != self.header {
            return Err(invalid("Spout sender changed"));
        }
        unsafe {
            self.ctx.CopyResource(&self.staging, &self.texture);
            self.ctx.Flush();
        }
        Ok(Some(&self.staging))
    }
    // Packet: width, height, BGRA flag (three little-endian u32s), then packed pixels.
    pub fn frame(&mut self) -> Result<Vec<u8>> {
        if self.gpu {
            return Err(invalid("Expected CPU receiver"));
        }
        let [_, w, h] = self.header;
        let stride = w as usize * 4;
        let mut out = Vec::with_capacity(12 + stride * h as usize);
        for n in [w, h, self.bgra as u32] {
            out.extend(n.to_le_bytes())
        }
        let lock = match access(&self.name) {
            Err(e) if e.code() == HRESULT::from_win32(ERROR_TIMEOUT.0) => return Ok(vec![]),
            v => v?,
        };
        if info(&self.name)? != self.header {
            return Err(invalid("Sender changed. Reconnect Spout."));
        }
        unsafe {
            self.ctx.CopyResource(&self.staging, &self.texture);
            let mut view = D3D11_MAPPED_SUBRESOURCE::default();
            self.ctx
                .Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut view))?;
            drop(lock);
            for y in 0..h as usize {
                let row = view.pData.cast::<u8>().add(y * view.RowPitch as usize);
                out.extend_from_slice(std::slice::from_raw_parts(row, stride))
            }
            self.ctx.Unmap(&self.staging, 0);
        }
        Ok(out)
    }
}

#[test]
fn shared_alpha_roundtrip() {
    use windows::Win32::Graphics::Dxgi::IDXGIResource;
    unsafe {
        let (dev, ctx) = device().unwrap();
        let desc = D3D11_TEXTURE2D_DESC {
            Width: 2,
            Height: 2,
            MipLevels: 1,
            ArraySize: 1,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BindFlags: (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as _,
            MiscFlags: D3D11_RESOURCE_MISC_SHARED.0 as _,
            ..Default::default()
        };
        let pixels = [1u8, 2, 3, 0, 4, 5, 6, 128, 7, 8, 9, 255, 10, 11, 12, 42];
        let data = D3D11_SUBRESOURCE_DATA {
            pSysMem: pixels.as_ptr().cast(),
            SysMemPitch: 8,
            SysMemSlicePitch: 0,
        };
        let mut tex = None;
        dev.CreateTexture2D(&desc, Some(&data), Some(&mut tex))
            .unwrap();
        let tex = tex.unwrap();
        ctx.Flush();
        let handle = tex
            .cast::<IDXGIResource>()
            .unwrap()
            .GetSharedHandle()
            .unwrap();
        let name = format!("ViryuneTest_{}", std::process::id());
        let key = name_bytes(&name).unwrap();
        let file = Owned(
            CreateFileMappingA(
                INVALID_HANDLE_VALUE,
                None,
                PAGE_READWRITE,
                0,
                280,
                PCSTR(key.as_ptr().cast()),
            )
            .unwrap(),
        );
        let view = MapViewOfFile(file.0, FILE_MAP_WRITE, 0, 0, 280);
        assert!(!view.Value.is_null());
        view.Value.cast::<[u32; 3]>().write([handle.0 as u32, 2, 2]);
        UnmapViewOfFile(view).unwrap();
        let packet = Receiver::open(&name).unwrap().frame().unwrap();
        assert_eq!(&packet[12..], &pixels);
        assert_eq!(packet[8], 1);
        let (device, context) = device().unwrap();
        let mut gpu = Receiver::gpu(&name, &device, &context).unwrap();
        let copy = gpu.update_gpu().unwrap().unwrap();
        let mut staging = None;
        let mut layout = D3D11_TEXTURE2D_DESC::default();
        copy.GetDesc(&mut layout);
        layout.Usage = D3D11_USAGE_STAGING;
        layout.BindFlags = 0;
        layout.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        device
            .CreateTexture2D(&layout, None, Some(&mut staging))
            .unwrap();
        let staging = staging.unwrap();
        context.CopyResource(&staging, copy);
        let mut mapped = D3D11_MAPPED_SUBRESOURCE::default();
        context
            .Map(&staging, 0, D3D11_MAP_READ, 0, Some(&mut mapped))
            .unwrap();
        let first_row = mapped.pData.cast::<[u8; 8]>().read();
        context.Unmap(&staging, 0);
        assert_eq!(first_row, pixels[..8]);
        drop(file);
        assert!(gpu.update_gpu().is_err());
        let panel = crate::output::panel::Panel::default();
        panel
            .request(&format!("start\navatar\n{name}\noff\n80\nno"))
            .unwrap();
        let wait = |expected: &str| {
            for _ in 0..120 {
                if panel.request("status").unwrap().starts_with(expected) {
                    return;
                }
                std::thread::sleep(std::time::Duration::from_millis(30));
            }
            panic!(
                "unexpected Spout status: {}",
                panel.request("status").unwrap()
            )
        };
        wait("live\tfalse");
        for width in [2, 4] {
            let mut replacement = None;
            dev.CreateTexture2D(
                &D3D11_TEXTURE2D_DESC {
                    Width: width,
                    ..desc
                },
                None,
                Some(&mut replacement),
            )
            .unwrap();
            let replacement = replacement.unwrap();
            let handle = replacement
                .cast::<IDXGIResource>()
                .unwrap()
                .GetSharedHandle()
                .unwrap();
            let file = Owned(
                CreateFileMappingA(
                    INVALID_HANDLE_VALUE,
                    None,
                    PAGE_READWRITE,
                    0,
                    280,
                    PCSTR(key.as_ptr().cast()),
                )
                .unwrap(),
            );
            let view = MapViewOfFile(file.0, FILE_MAP_WRITE, 0, 0, 280);
            assert!(!view.Value.is_null());
            view.Value
                .cast::<[u32; 3]>()
                .write([handle.0 as u32, width, 2]);
            UnmapViewOfFile(view).unwrap();
            wait("live\ttrue");
            drop(file);
            wait("live\tfalse");
        }
        panel.request("stop").unwrap();
    }
}
