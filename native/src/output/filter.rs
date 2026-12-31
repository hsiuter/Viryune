//! Prepares the avatar picture for blending, entirely on the GPU.
//! Senders such as VTube Studio may leave a color in fully transparent pixels. Premultiplied
//! blending would add that color to the game, so color never exceeds alpha here.
use super::*;
use windows::Win32::Graphics::Direct3D::{Fxc::D3DCompile, *};

const SHADER: &str = r#"
Texture2D<float4> image : register(t0);
cbuffer Options : register(b0) { float4 key; float4 range; };
float4 vs(uint id : SV_VertexID) : SV_Position {
    return float4(id == 1 ? 3 : -1, id == 2 ? -3 : 1, 0, 1);
}
float2 chroma(float3 c) {
    float y = dot(c, float3(.299, .587, .114));
    return float2((c.b - y) * .564, (c.r - y) * .713);
}
float4 ps(float4 at : SV_Position) : SV_Target {
    float4 c = image.Load(int3(at.xy, 0));
    c.rgb = min(c.rgb, c.a);
    if (key.a > 0 && c.a > 0) {
        float3 color = c.rgb / c.a;
        // Hue decides for green or blue screens, so shading on the screen is removed too.
        // Black, gray and white have no hue and are compared directly.
        float far = length(chroma(key.rgb)) > .1
            ? distance(chroma(color), chroma(key.rgb)) * 1.2
            : distance(color, key.rgb) * .6;
        float keep = smoothstep(range.x, range.x + range.y, far);
        // Taking the key color out of mixed edge pixels avoids a colored outline.
        color = clamp(color - key.rgb * (1 - keep), 0, keep);
        c = float4(color, keep) * c.a;
    }
    return c;
}
"#;
fn compile(entry: PCSTR, target: PCSTR) -> Result<Vec<u8>> {
    let (mut code, mut errors) = (None, None);
    unsafe {
        D3DCompile(
            SHADER.as_ptr().cast(),
            SHADER.len(),
            None,
            None,
            None,
            entry,
            target,
            0,
            0,
            &mut code,
            Some(&mut errors),
        )
        .map_err(|e| {
            let text = errors.map(|b: ID3DBlob| {
                let raw =
                    std::slice::from_raw_parts(b.GetBufferPointer().cast(), b.GetBufferSize());
                String::from_utf8_lossy(raw).into_owned()
            });
            Error::new(e.code(), text.unwrap_or_default())
        })?;
        let code = code.ok_or_else(|| Error::from(E_POINTER))?;
        Ok(
            std::slice::from_raw_parts(code.GetBufferPointer().cast::<u8>(), code.GetBufferSize())
                .to_vec(),
        )
    }
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Chroma {
    pub color: Option<[u8; 3]>,
    /// 0 to 100.
    pub strength: u32,
}
impl Default for Chroma {
    fn default() -> Self {
        Self {
            color: None,
            strength: 30,
        }
    }
}
impl Chroma {
    /// "" turns the key off, otherwise "#rrggbb".
    pub fn parse(color: &str, strength: u32) -> std::result::Result<Self, String> {
        let color = if color.is_empty() {
            None
        } else {
            let hex = color
                .strip_prefix('#')
                .filter(|h| h.len() == 6 && h.bytes().all(|b| b.is_ascii_hexdigit()))
                .ok_or("無效數值")?;
            let v = u32::from_str_radix(hex, 16).map_err(|_| "無效數值")?;
            Some([(v >> 16) as u8, (v >> 8) as u8, v as u8])
        };
        if strength > 100 {
            return Err("無效數值".into());
        }
        Ok(Self { color, strength })
    }
    pub fn text(&self) -> String {
        self.color
            .map(|[r, g, b]| format!("#{r:02x}{g:02x}{b:02x}"))
            .unwrap_or_default()
    }
    fn constants(&self) -> [f32; 8] {
        let [r, g, b] = self.color.unwrap_or_default().map(|v| v as f32 / 255.);
        let on = self.color.is_some() as u32 as f32;
        let reach = 0.02 + self.strength as f32 * 0.006;
        [r, g, b, on, reach, 0.12, 0., 0.]
    }
}
/// Bound to one received texture. Create it again when the sender changes.
pub(super) struct Filter {
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    options: ID3D11Buffer,
    input: ID3D11ShaderResourceView,
    target: ID3D11RenderTargetView,
    size: (u32, u32),
    pub bitmap: ID2D1Bitmap1,
}
impl Filter {
    pub unsafe fn new(g: &Graphics, source: &ID3D11Texture2D) -> Result<Self> {
        let (mut vs, mut ps) = (None, None);
        g.dev
            .CreateVertexShader(&compile(s!("vs"), s!("vs_4_0"))?, None, Some(&mut vs))?;
        g.dev
            .CreatePixelShader(&compile(s!("ps"), s!("ps_4_0"))?, None, Some(&mut ps))?;
        let mut options = None;
        g.dev.CreateBuffer(
            &D3D11_BUFFER_DESC {
                ByteWidth: 32,
                Usage: D3D11_USAGE_DEFAULT,
                BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                ..Default::default()
            },
            None,
            Some(&mut options),
        )?;
        let mut desc = D3D11_TEXTURE2D_DESC::default();
        source.GetDesc(&mut desc);
        desc.Format = BGRA;
        desc.Usage = D3D11_USAGE_DEFAULT;
        desc.BindFlags = (D3D11_BIND_SHADER_RESOURCE.0 | D3D11_BIND_RENDER_TARGET.0) as u32;
        desc.CPUAccessFlags = 0;
        desc.MiscFlags = 0;
        let (mut output, mut input, mut target) = (None, None, None);
        g.dev.CreateTexture2D(&desc, None, Some(&mut output))?;
        let output = output.unwrap();
        g.dev
            .CreateShaderResourceView(source, None, Some(&mut input))?;
        g.dev
            .CreateRenderTargetView(&output, None, Some(&mut target))?;
        Ok(Self {
            vs: vs.unwrap(),
            ps: ps.unwrap(),
            options: options.unwrap(),
            input: input.unwrap(),
            target: target.unwrap(),
            size: (desc.Width, desc.Height),
            bitmap: g.bitmap(&output, true)?,
        })
    }
    pub unsafe fn apply(&self, g: &Graphics, chroma: &Chroma) {
        let c = &g.ctx;
        c.UpdateSubresource(
            &self.options,
            0,
            None,
            chroma.constants().as_ptr().cast(),
            0,
            0,
        );
        c.OMSetRenderTargets(Some(&[Some(self.target.clone())]), None);
        c.OMSetBlendState(None, None, u32::MAX);
        c.OMSetDepthStencilState(None, 0);
        c.RSSetState(None);
        c.RSSetViewports(Some(&[D3D11_VIEWPORT {
            Width: self.size.0 as f32,
            Height: self.size.1 as f32,
            MaxDepth: 1.,
            ..Default::default()
        }]));
        c.IASetInputLayout(None);
        c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c.VSSetShader(&self.vs, None);
        c.GSSetShader(None, None);
        c.PSSetShader(&self.ps, None);
        c.PSSetConstantBuffers(0, Some(&[Some(self.options.clone())]));
        c.PSSetShaderResources(0, Some(&[Some(self.input.clone())]));
        c.Draw(3, 0);
        // The next frame copies into the input, and Direct2D reads the output.
        c.PSSetShaderResources(0, Some(&[None]));
        c.OMSetRenderTargets(None, None);
    }
}
#[test]
fn chroma_settings() {
    let c = Chroma::parse("#00Ff10", 40).unwrap();
    assert_eq!(
        (c.color, c.text().as_str()),
        (Some([0, 255, 16]), "#00ff10")
    );
    assert_eq!(Chroma::parse("", 30).unwrap(), Chroma::default());
    for bad in ["00ff00", "#0f0", "#gggggg", "#+12345"] {
        assert!(Chroma::parse(bad, 30).is_err(), "{bad}");
    }
    assert!(Chroma::parse("", 101).is_err());
}
/// Draws one avatar pixel [b, g, r, a] over an orange game picture and returns the result.
#[cfg(test)]
fn over_game(pixel: [u8; 4], chroma: Chroma) -> [u8; 3] {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let mode = Mode::default();
        let output = window("Viryune test", false, mode).unwrap();
        let g = Graphics::new(output.0, mode).unwrap();
        let game = layer(&g, [20, 100, 200, 255], false, 16, 9);
        let source = texture(&g, pixel, 4, 4);
        let filter = Filter::new(&g, &source).unwrap();
        filter.apply(&g, &chroma);
        let layout = Layout {
            x: 640.,
            y: 360.,
            ..Default::default()
        };
        g.draw(Some(&game), Some(&filter.bitmap), &layout, false)
            .unwrap();
        let seen = g.read(640, 360);
        assert_eq!(g.read(1200, 360), [20, 100, 200], "outside the avatar");
        seen
    }
}
#[test]
fn transparent_background_of_any_color_leaves_the_game_unchanged() {
    for background in [
        [0, 0, 0, 0],
        [0, 255, 0, 0],
        [255, 0, 255, 0],
        [255, 255, 255, 0],
    ] {
        assert_eq!(
            over_game(background, Chroma::default()),
            [20, 100, 200],
            "{background:?}"
        );
    }
    // Correct premultiplied input is not altered, opaque black included.
    assert_eq!(over_game([0, 0, 0, 255], Chroma::default()), [0, 0, 0]);
    let half = over_game([0, 0, 128, 128], Chroma::default());
    assert!(half[0].abs_diff(10) < 2 && half[1].abs_diff(50) < 2 && half[2].abs_diff(228) < 2);
}
/// Why the filter exists: without it, a leftover background color is added to the game.
#[test]
fn unfiltered_transparent_color_would_tint_the_game() {
    unsafe {
        let _ = RoInitialize(RO_INIT_MULTITHREADED);
        let output = window("Viryune test", false, Mode::default()).unwrap();
        let g = Graphics::new(output.0, Mode::default()).unwrap();
        let game = layer(&g, [20, 100, 200, 255], false, 16, 9);
        let green = layer(&g, [0, 100, 0, 0], true, 4, 4);
        let layout = Layout {
            x: 640.,
            y: 360.,
            ..Default::default()
        };
        g.draw(Some(&game), Some(&green), &layout, false).unwrap();
        assert_eq!(g.read(640, 360), [20, 200, 200]);
    }
}
#[test]
fn chroma_key_removes_only_the_chosen_color() {
    let game = [20, 100, 200];
    for (color, screen, shade) in [
        ("#00ff00", [0, 255, 0, 255], [30, 215, 30, 255]),
        ("#0000ff", [255, 0, 0, 255], [215, 30, 30, 255]),
        ("#000000", [0, 0, 0, 255], [6, 6, 6, 255]),
    ] {
        let chroma = Chroma::parse(color, 30).unwrap();
        assert_eq!(over_game(screen, chroma), game, "{color}");
        assert_eq!(over_game(shade, chroma), game, "{color} shaded");
        // Skin, white and red stay as they are.
        for kept in [[170, 200, 240], [255, 255, 255], [40, 40, 220]] {
            let seen = over_game([kept[0], kept[1], kept[2], 255], chroma);
            assert!(
                (0..3).all(|i| seen[i].abs_diff(kept[i]) < 3),
                "{color} {kept:?} {seen:?}"
            );
        }
    }
    assert_eq!(over_game([0, 255, 0, 255], Chroma::default()), [0, 255, 0]);
}
