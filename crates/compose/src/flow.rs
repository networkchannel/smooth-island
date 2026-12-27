//! A picture that moves like silk under water. A thread of its own draws it with a small shader and
//! rests while nobody can see it; the interface only gets a surface to put somewhere.
use crate::gfx::Gfx;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Direct3D::Fxc::D3DCompile;
use windows::Win32::Graphics::Direct3D::*;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::System::WinRT::Composition::ICompositorInterop;
use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;
use windows::UI::Composition::ICompositionSurface;

/// Slow water needs no more pictures a second than this.
const RATE: f32 = 42.0;

const SHADER: &str = r"
cbuffer C : register(b0) { float2 res; float2 mouse; float t; float grow; float2 rest; };
Texture2D tex : register(t0);
SamplerState smp : register(s0);
float4 vs(uint i : SV_VertexID) : SV_Position {
    // Clockwise, or it would be taken for the back of something and left out.
    return float4(i == 2 ? 3 : -1, i == 1 ? 3 : -1, 0, 1);
}
float4 ps(float4 at : SV_Position) : SV_Target {
    float2 uv = at.xy / res;
    float asp = res.x / res.y;
    float2 p = float2(uv.x * asp, uv.y);
    // Long slow waves, bent by one another so that they never look the same twice.
    float2 d;
    d.x = 0.55 * sin(p.y * 2.6 + t * 0.34 + 1.3 * sin(p.x * 1.1 - t * 0.19)) + 0.22 * sin(p.y * 4.7 - t * 0.27 + p.x * 1.9);
    d.y = 0.85 * sin(p.x * 2.1 - t * 0.29 + 1.1 * sin(p.y * 1.7 + t * 0.23)) + 0.28 * sin(p.x * 4.1 + t * 0.41 - p.y * 1.3);
    float2 look = (mouse - 0.5) * 0.012;
    // A little closer than the picture is, so that its edges are never seen.
    float2 q = 0.5 + (uv - 0.5) * (1.0 - 0.075 * grow) + (float2(d.x / asp, d.y) * 0.019 + look) * grow;
    float3 c = tex.Sample(smp, q).rgb;
    // Light runs over the waves, and gathers where the pointer is. What is dark stays dark.
    float sheen = pow(saturate(0.5 + 0.5 * sin(p.x * 1.5 + p.y * 1.2 - t * 0.38 + d.y * 0.9)), 5.0);
    float2 m = p - float2(mouse.x * asp, mouse.y);
    c *= 1.0 + grow * (0.17 * sheen + 0.13 * exp(-dot(m, m) * 7.0) - 0.03);
    // The Dynamic Island hangs in a soft shade.
    c *= 1.0 - 0.34 * grow * pow(saturate(1.0 - uv.y / 0.13), 2.0);
    // Dark gradients show steps without a grain finer than one of them.
    float n = frac(52.9829189 * frac(dot(at.xy, float2(0.06711056, 0.00583715))));
    return float4(c + (n - 0.5) / 255.0, 1);
}";

/// How far the movement has set in after a while: gently, from the picture as it is.
fn grown(t: f32) -> f32 {
    let x = (t / 3.0).clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

#[derive(Clone, Copy, PartialEq)]
enum Now {
    Runs,
    Rests,
    Ends,
}
pub struct Flow {
    state: Arc<(Mutex<Now>, Condvar)>,
    thread: Option<std::thread::JoinHandle<()>>,
    pub surface: ICompositionSurface,
}
impl Flow {
    /// `bgra`: a picture with the shape of the screen, which is at `x`, `y` and `w`×`h` large.
    pub fn new(gfx: &Gfx, bgra: &[u8], (pw, ph): (u32, u32), (x, y, w, h): (i32, i32, i32, i32)) -> Result<Flow> {
        if pw == 0 || ph == 0 || bgra.len() < (pw * ph * 4) as usize {
            return Err(Error::from(E_INVALIDARG));
        }
        let scene = Scene::new(bgra, (pw, ph), (x, y, w, h))?;
        let surface = unsafe { gfx.compositor.cast::<ICompositorInterop>()?.CreateCompositionSurfaceForSwapChain(&scene.chain)? };
        // There is something to see from the start.
        scene.draw(0.0, (0.5, 0.5), 0)?;
        let state = Arc::new((Mutex::new(Now::Runs), Condvar::new()));
        let theirs = state.clone();
        let thread = std::thread::Builder::new().name("wallpaper flow".into()).spawn(move || scene.run(&theirs)).map_err(|_| Error::from(E_FAIL))?;
        Ok(Flow { state, thread: Some(thread), surface })
    }
    fn tell(&self, n: Now) {
        if let Ok(mut s) = self.state.0.lock() {
            *s = n;
        }
        self.state.1.notify_all();
    }
    pub fn rest(&self, on: bool) {
        self.tell(if on { Now::Rests } else { Now::Runs });
    }
}
impl Drop for Flow {
    fn drop(&mut self) {
        self.tell(Now::Ends);
        if let Some(t) = self.thread.take() {
            let _ = t.join();
        }
    }
}

#[repr(C)]
struct Constants {
    res: [f32; 2],
    mouse: [f32; 2],
    t: f32,
    grow: f32,
    rest: [f32; 2],
}

struct Scene {
    ctx: ID3D11DeviceContext,
    chain: IDXGISwapChain1,
    target: ID3D11RenderTargetView,
    picture: ID3D11ShaderResourceView,
    sampler: ID3D11SamplerState,
    vs: ID3D11VertexShader,
    ps: ID3D11PixelShader,
    constants: ID3D11Buffer,
    at: (i32, i32, i32, i32),
}
// The device is made without `SINGLETHREADED`, and its context is only ever used by one thread at
// a time: the one that makes the scene, and then the one it is moved to.
unsafe impl Send for Scene {}

fn compile(entry: PCSTR, target: PCSTR) -> Result<ID3DBlob> {
    unsafe {
        let mut out = None;
        D3DCompile(SHADER.as_ptr() as _, SHADER.len(), None, None, None, entry, target, 0, 0, &mut out, None)?;
        out.ok_or(Error::from(E_FAIL))
    }
}
fn bytes(b: &ID3DBlob) -> &[u8] {
    unsafe { std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()) }
}

impl Scene {
    fn new(bgra: &[u8], (pw, ph): (u32, u32), at: (i32, i32, i32, i32)) -> Result<Scene> {
        unsafe {
            let (mut dev, mut ctx) = (None, None);
            D3D11CreateDevice(None, D3D_DRIVER_TYPE_HARDWARE, HMODULE::default(), D3D11_CREATE_DEVICE_BGRA_SUPPORT, None, D3D11_SDK_VERSION, Some(&mut dev), None, Some(&mut ctx))?;
            let (dev, ctx) = (dev.ok_or(Error::from(E_FAIL))?, ctx.ok_or(Error::from(E_FAIL))?);
            let one = DXGI_SAMPLE_DESC { Count: 1, Quality: 0 };
            let d = D3D11_TEXTURE2D_DESC {
                Width: pw,
                Height: ph,
                MipLevels: 1,
                ArraySize: 1,
                Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                SampleDesc: one,
                Usage: D3D11_USAGE_IMMUTABLE,
                BindFlags: D3D11_BIND_SHADER_RESOURCE.0 as u32,
                ..Default::default()
            };
            let data = D3D11_SUBRESOURCE_DATA { pSysMem: bgra.as_ptr() as _, SysMemPitch: pw * 4, SysMemSlicePitch: 0 };
            let mut tex = None;
            dev.CreateTexture2D(&d, Some(&data), Some(&mut tex))?;
            let mut picture = None;
            dev.CreateShaderResourceView(&tex.ok_or(Error::from(E_FAIL))?, None, Some(&mut picture))?;
            let factory: IDXGIFactory2 = dev.cast::<IDXGIDevice>()?.GetAdapter()?.GetParent()?;
            let chain = factory.CreateSwapChainForComposition(
                &dev,
                &DXGI_SWAP_CHAIN_DESC1 {
                    Width: at.2 as u32,
                    Height: at.3 as u32,
                    Format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    SampleDesc: one,
                    BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
                    BufferCount: 2,
                    Scaling: DXGI_SCALING_STRETCH,
                    SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
                    AlphaMode: DXGI_ALPHA_MODE_IGNORE,
                    ..Default::default()
                },
                None,
            )?;
            let mut target = None;
            dev.CreateRenderTargetView(&chain.GetBuffer::<ID3D11Texture2D>(0)?, None, Some(&mut target))?;
            let mut sampler = None;
            let clamp = D3D11_TEXTURE_ADDRESS_CLAMP;
            dev.CreateSamplerState(
                &D3D11_SAMPLER_DESC { Filter: D3D11_FILTER_MIN_MAG_MIP_LINEAR, AddressU: clamp, AddressV: clamp, AddressW: clamp, MaxLOD: f32::MAX, ..Default::default() },
                Some(&mut sampler),
            )?;
            let (v, p) = (compile(s!("vs"), s!("vs_4_0"))?, compile(s!("ps"), s!("ps_4_0"))?);
            let (mut vs, mut ps) = (None, None);
            dev.CreateVertexShader(bytes(&v), None, Some(&mut vs))?;
            dev.CreatePixelShader(bytes(&p), None, Some(&mut ps))?;
            let mut constants = None;
            let b = D3D11_BUFFER_DESC { ByteWidth: size_of::<Constants>() as u32, Usage: D3D11_USAGE_DEFAULT, BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32, ..Default::default() };
            dev.CreateBuffer(&b, None, Some(&mut constants))?;
            let none = || Error::from(E_FAIL);
            Ok(Scene {
                ctx,
                chain,
                target: target.ok_or_else(none)?,
                picture: picture.ok_or_else(none)?,
                sampler: sampler.ok_or_else(none)?,
                vs: vs.ok_or_else(none)?,
                ps: ps.ok_or_else(none)?,
                constants: constants.ok_or_else(none)?,
                at,
            })
        }
    }
    fn draw(&self, t: f32, mouse: (f32, f32), wait: u32) -> Result<()> {
        self.paint(t, mouse);
        unsafe { self.chain.Present(wait, DXGI_PRESENT::default()).ok() }
    }
    fn paint(&self, t: f32, mouse: (f32, f32)) {
        unsafe {
            let c = &self.ctx;
            let (w, h) = (self.at.2 as f32, self.at.3 as f32);
            let k = Constants { res: [w, h], mouse: [mouse.0, mouse.1], t, grow: grown(t), rest: [0.0; 2] };
            c.UpdateSubresource(&self.constants, 0, None, &k as *const _ as _, 0, 0);
            c.OMSetRenderTargets(Some(&[Some(self.target.clone())]), None);
            c.RSSetViewports(Some(&[D3D11_VIEWPORT { Width: w, Height: h, MaxDepth: 1.0, ..Default::default() }]));
            c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
            c.VSSetShader(&self.vs, None);
            c.PSSetShader(&self.ps, None);
            c.PSSetConstantBuffers(0, Some(&[Some(self.constants.clone())]));
            c.PSSetShaderResources(0, Some(&[Some(self.picture.clone())]));
            c.PSSetSamplers(0, Some(&[Some(self.sampler.clone())]));
            c.Draw(3, 0);
        }
    }
    fn run(self, state: &(Mutex<Now>, Condvar)) {
        let frame = Duration::from_secs_f32(1.0 / RATE);
        let (mut t, mut mouse) = (0.0f32, (0.5f32, 0.5f32));
        let mut last = Instant::now();
        loop {
            {
                let Ok(mut s) = state.0.lock() else { return };
                // Asleep until told, or until the next picture is due.
                while *s == Now::Rests {
                    let Ok(next) = state.1.wait(s) else { return };
                    s = next;
                    last = Instant::now();
                }
                if *s == Now::Runs {
                    let Ok(next) = state.1.wait_timeout(s, frame.saturating_sub(last.elapsed())) else { return };
                    s = next.0;
                }
                match *s {
                    Now::Ends => return,
                    Now::Rests => continue,
                    Now::Runs => {}
                }
            }
            let dt = last.elapsed().as_secs_f32().min(0.1);
            last = Instant::now();
            t += dt;
            let mut p = POINT::default();
            if unsafe { GetCursorPos(&mut p) }.is_ok() {
                let (x, y, w, h) = self.at;
                let to = (((p.x - x) as f32 / w as f32).clamp(0.0, 1.0), ((p.y - y) as f32 / h as f32).clamp(0.0, 1.0));
                let k = 1.0 - (-dt * 3.2).exp();
                mouse = (mouse.0 + (to.0 - mouse.0) * k, mouse.1 + (to.1 - mouse.1) * k);
            }
            // The device can be taken away. The last picture stays until the wallpaper is made again.
            if self.draw(t, mouse, 1).is_err() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn the_movement_sets_in_from_the_picture_as_it_is() {
        assert_eq!((grown(0.0), grown(3.0), grown(99.0)), (0.0, 1.0, 1.0));
        assert!((0..60).all(|i| grown(i as f32 / 20.0) <= grown((i + 1) as f32 / 20.0)));
        assert!(grown(0.1) < 0.01);
    }
    #[test]
    fn the_shader_compiles_and_the_constants_fit() {
        assert!(compile(s!("vs"), s!("vs_4_0")).is_ok() && compile(s!("ps"), s!("ps_4_0")).is_ok());
        // Constant buffers come in pieces of 16 bytes.
        assert_eq!(size_of::<Constants>(), 32);
    }
    #[test]
    fn the_picture_is_really_drawn() {
        // Blue on the left, red on the right, as BGRA.
        let bgra: Vec<u8> = (0..64 * 36).flat_map(|i| if i % 64 < 32 { [200, 40, 20, 255] } else { [20, 40, 200, 255] }).collect();
        // Not every machine that builds this has a graphics card.
        let Ok(s) = Scene::new(&bgra, (64, 36), (0, 0, 64, 36)) else { return };
        let seen = |t: f32| unsafe {
            s.paint(t, (0.5, 0.5));
            let from: ID3D11Texture2D = s.chain.GetBuffer(0).unwrap();
            let mut d = D3D11_TEXTURE2D_DESC::default();
            from.GetDesc(&mut d);
            (d.Usage, d.BindFlags, d.CPUAccessFlags, d.MiscFlags) = (D3D11_USAGE_STAGING, 0, D3D11_CPU_ACCESS_READ.0 as u32, 0);
            let mut to = None;
            s.ctx.GetDevice().unwrap().CreateTexture2D(&d, None, Some(&mut to)).unwrap();
            let to = to.unwrap();
            s.ctx.CopyResource(&to, &from);
            let mut m = D3D11_MAPPED_SUBRESOURCE::default();
            s.ctx.Map(&to, 0, D3D11_MAP_READ, 0, Some(&mut m)).unwrap();
            let at = |x: usize, y: usize| std::ptr::read_unaligned((m.pData as *const u8).add(y * m.RowPitch as usize + x * 4) as *const [u8; 4]);
            (at(8, 20), at(56, 20))
        };
        // At first exactly the picture, give or take the grain.
        let (l, r) = seen(0.0);
        assert!((198..=202).contains(&l[0]) && (18..=22).contains(&l[2]), "{l:?}");
        assert!((198..=202).contains(&r[2]) && (18..=22).contains(&r[0]), "{r:?}");
        // Later it still is that picture, only in motion.
        let (l, r) = seen(20.0);
        assert!(l[0] > 150 && l[2] < 60 && r[2] > 150 && r[0] < 60, "{l:?} {r:?}");
    }
}
