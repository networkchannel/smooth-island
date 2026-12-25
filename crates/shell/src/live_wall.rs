//! GPU-driven animated Liquid Glass wallpaper layer placed behind desktop icons.
//!
//! Uses `Windows.UI.Composition` forever-looping keyframe animations so once created it costs
//! zero CPU and pauses completely when a fullscreen window covers the screen or the display is off.
use smooth_compose::glass::span;
use smooth_compose::{Bitmap, Gfx, Layer};
use smooth_core::color::Color;
use std::rc::Rc;
use std::time::Duration;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::WinRT::Composition::ICompositorDesktopInterop;
use windows::Win32::UI::WindowsAndMessaging::*;
use windows::UI::Composition::Desktop::DesktopWindowTarget;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub struct LiveWall {
    hwnd: isize,
    parent: isize,
    defview: isize,
    root: ContainerVisual,
    _target: DesktopWindowTarget,
    _layers: Vec<Layer>,
    paused: bool,
}

unsafe extern "system" fn wnd_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    unsafe { DefWindowProcW(h, m, w, l) }
}

fn ensure_class() -> Result<()> {
    static DONE: std::sync::Once = std::sync::Once::new();
    let mut err = None;
    DONE.call_once(|| unsafe {
        let hi = match GetModuleHandleW(None) {
            Ok(h) => h,
            Err(e) => {
                err = Some(e);
                return;
            }
        };
        let wc = WNDCLASSW {
            lpfnWndProc: Some(wnd_proc),
            hInstance: hi.into(),
            lpszClassName: w!("SmoothWallpaper"),
            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            let e = Error::from_thread();
            if e.code().0 as u32 != 0x80070582 {
                err = Some(e);
            }
        }
    });
    match err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// Find `(parent, defview)` behind which the live wallpaper must sit on Windows 11 24H2/25H2 and older.
fn desktop_anchor() -> Option<(HWND, HWND)> {
    unsafe {
        let progman = FindWindowW(w!("Progman"), None).ok()?;
        // Ask Explorer to expose the desktop icon host cleanly (classic 0x052C handshake).
        let mut res = 0usize;
        let _ = SendMessageTimeoutW(progman, 0x052C, WPARAM(0x0D), LPARAM(1), SMTO_NORMAL, 200, Some(&mut res));
        if let Ok(def) = FindWindowExW(Some(progman), None, w!("SHELLDLL_DefView"), None) {
            if !def.is_invalid() {
                return Some((progman, def));
            }
        }
        // Fallback for older Windows 11 / 10 builds where SHELLDLL_DefView sits inside a top-level WorkerW.
        struct Found(Option<(HWND, HWND)>);
        unsafe extern "system" fn find_def(h: HWND, l: LPARAM) -> BOOL {
            unsafe {
                if let Ok(def) = FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None) {
                    if !def.is_invalid() {
                        (*(l.0 as *mut Found)).0 = Some((h, def));
                        return false.into();
                    }
                }
                true.into()
            }
        }
        let mut found = Found(None);
        let _ = EnumWindows(Some(find_def), LPARAM(&mut found as *mut _ as isize));
        found.0
    }
}

fn orb_pixels(size: u32, col: Color) -> Vec<u8> {
    let half = size as f32 / 2.0;
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size {
        for x in 0..size {
            let dx = (x as f32 + 0.5 - half) / half;
            let dy = (y as f32 + 0.5 - half) / half;
            let d = (dx * dx + dy * dy).sqrt().min(1.0);
            let falloff = (1.0 - d).powf(2.4);
            let a = (falloff * col.a).clamp(0.0, 1.0);
            // Premultiplied BGRA
            let pm = |v: f32| (v.clamp(0.0, 1.0) * a * 255.0).round() as u8;
            out.extend_from_slice(&[pm(col.b), pm(col.g), pm(col.r), (a * 255.0).round() as u8]);
        }
    }
    out
}

fn vignette_pixels(w: u32, h: u32) -> Vec<u8> {
    let mut out = Vec::with_capacity((w * h * 4) as usize);
    for y in 0..h {
        let t = 1.0 - (y as f32 / h.max(1) as f32);
        let a = (t * t * 0.58).clamp(0.0, 1.0);
        let ab = (a * 255.0).round() as u8;
        for _ in 0..w {
            out.extend_from_slice(&[0, 0, 0, ab]);
        }
    }
    out
}

fn loop_scalar(c: &Compositor, v: &impl Interface, prop: &HSTRING, from: f32, to: f32, secs: u64) -> Result<()> {
    let v: Visual = v.cast()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    let ease = c.CreateCubicBezierEasingFunction(Vector2 { X: 0.42, Y: 0.0 }, Vector2 { X: 0.58, Y: 1.0 })?;
    a.InsertKeyFrame(0.0, from)?;
    a.InsertKeyFrameWithEasingFunction(0.5, to, &ease)?;
    a.InsertKeyFrameWithEasingFunction(1.0, from, &ease)?;
    a.SetDuration(span(Duration::from_secs(secs)))?;
    a.SetIterationBehavior(AnimationIterationBehavior::Forever)?;
    v.StartAnimation(prop, &a)
}

impl LiveWall {
    pub fn new(gfx: &Rc<Gfx>, wall: &Bitmap, accent: Color) -> Option<Self> {
        let res = Self::try_new(gfx, wall, accent);
        res.ok()
    }

    fn try_new(gfx: &Rc<Gfx>, wall: &Bitmap, accent: Color) -> Result<Self> {
        ensure_class()?;
        let (parent, defview) = desktop_anchor().ok_or_else(|| Error::from_hresult(E_FAIL))?;
        let (vx, vy, vw, vh) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if vw <= 0 || vh <= 0 {
            return Err(Error::from_hresult(E_FAIL));
        }
        let hi = unsafe { GetModuleHandleW(None)? };
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let hwnd = unsafe {
            CreateWindowExW(ex, w!("SmoothWallpaper"), w!("SmoothWallpaper"), WS_POPUP, vx, vy, vw, vh, None, None, Some(hi.into()), None)?
        };
        let setup = (|| -> Result<(ContainerVisual, DesktopWindowTarget, Vec<Layer>)> {
            let c = &gfx.compositor;
            // Create composition target BEFORE reparenting so DWM binds the visual tree cleanly.
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)? };
            let root = c.CreateContainerVisual()?;
            root.SetSize(Vector2 { X: vw as f32, Y: vh as f32 })?;
            target.SetRoot(&root)?;

            let mut layers = Vec::with_capacity(5);
            // 1. Base wallpaper at full desktop resolution with subtle Ken Burns breathing
            let full = smooth_platform::wallpaper::pixels(
                &smooth_platform::wallpaper::current(vx + vw / 2, vy + vh / 2),
                vw.min(3840) as u32,
                vh.min(2160) as u32,
            );
            let full_bmp = Bitmap::new(full.w, full.h, full.bgra);
            let wall_ref = if full_bmp.w >= wall.w { &full_bmp } else { wall };
            let base_layer = gfx.layer()?;
            base_layer.paint(wall_ref.w as f32, wall_ref.h as f32, 1.0, |p| p.image(wall_ref, p.area(), 0.0, 1.0))?;
            base_layer.stretch()?;
            let bg = c.CreateSpriteVisual()?;
            bg.SetBrush(base_layer.brush())?;
            bg.SetSize(Vector2 { X: vw as f32, Y: vh as f32 })?;
            bg.SetCenterPoint(Vector3 { X: vw as f32 * 0.5, Y: vh as f32 * 0.5, Z: 0.0 })?;
            root.Children()?.InsertAtTop(&bg)?;
            loop_scalar(c, &bg, h!("Scale.X"), 1.03, 1.085, 26)?;
            loop_scalar(c, &bg, h!("Scale.Y"), 1.03, 1.085, 26)?;
            loop_scalar(c, &bg, h!("Offset.X"), -14.0, 14.0, 34)?;
            loop_scalar(c, &bg, h!("Offset.Y"), -8.0, 8.0, 42)?;
            layers.push(base_layer);

            // 2. Three soft drifting Liquid Glass radial light orbs
            let specs = [
                (Color { r: 0.14, g: 0.42, b: 0.98, a: 0.90 }, vw as f32 * 0.62, -vw as f32 * 0.08, -vh as f32 * 0.14, vw as f32 * 0.06, vh as f32 * 0.04, 19u64, 0.14f32, 0.30f32),
                (Color { r: 0.12, g: 0.78, b: 0.96, a: 0.85 }, vw as f32 * 0.54, vw as f32 * 0.54, vh as f32 * 0.46, vw as f32 * 0.42, vh as f32 * 0.32, 25u64, 0.12f32, 0.28f32),
                (Color { r: accent.r, g: accent.g, b: accent.b, a: 0.88 }, vw as f32 * 0.58, vw as f32 * 0.22, vh as f32 * 0.30, vw as f32 * 0.36, vh as f32 * 0.18, 31u64, 0.14f32, 0.32f32),
            ];
            let n = 192u32;
            for (col, dia, x0, y0, x1, y1, dur, o0, o1) in specs {
                let px = orb_pixels(n, col);
                let l = gfx.layer()?;
                l.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
                l.stretch()?;
                let v = c.CreateSpriteVisual()?;
                v.SetBrush(l.brush())?;
                v.SetSize(Vector2 { X: dia, Y: dia })?;
                v.SetOpacity(o0)?;
                root.Children()?.InsertAtTop(&v)?;
                loop_scalar(c, &v, h!("Offset.X"), x0, x1, dur)?;
                loop_scalar(c, &v, h!("Offset.Y"), y0, y1, dur + 7)?;
                loop_scalar(c, &v, h!("Opacity"), o0, o1, dur - 4)?;
                layers.push(l);
            }

            // 3. Soft OLED top vignette to frame the Dynamic Island
            let vh_top = 128u32;
            let vig_px = vignette_pixels(4, vh_top);
            let vig_layer = gfx.layer()?;
            vig_layer.paint(4.0, vh_top as f32, 1.0, |p| p.raw(4, vh_top, &vig_px))?;
            vig_layer.stretch()?;
            let vig = c.CreateSpriteVisual()?;
            vig.SetBrush(vig_layer.brush())?;
            vig.SetSize(Vector2 { X: vw as f32, Y: vh_top as f32 })?;
            root.Children()?.InsertAtTop(&vig)?;
            layers.push(vig_layer);

            // Attach strictly behind desktop icons (SHELLDLL_DefView) as a real WS_CHILD.
            // Keeping WS_POPUP lets Windows raise it above SHELLDLL_DefView on ShowWindow, hiding desktop icons.
            unsafe {
                let _ = SetParent(hwnd, Some(parent));
                let cur = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                let next = (cur & !WS_POPUP.0) | WS_CHILD.0 | WS_CLIPSIBLINGS.0;
                let _ = SetWindowLongW(hwnd, GWL_STYLE, next as i32);
                let _ = SetWindowPos(hwnd, Some(defview), 0, 0, vw, vh, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
            }
            Ok((root, target, layers))
        })();
        match setup {
            Ok((root, target, layers)) => Ok(Self {
                hwnd: hwnd.0 as isize,
                parent: parent.0 as isize,
                defview: defview.0 as isize,
                root,
                _target: target,
                _layers: layers,
                paused: false,
            }),
            Err(e) => {
                unsafe {
                    let _ = DestroyWindow(hwnd);
                }
                Err(e)
            }
        }
    }

    fn ensure_behind(&mut self, show: bool) {
        let hwnd = HWND(self.hwnd as _);
        unsafe {
            let mut parent = HWND(self.parent as _);
            let mut defview = HWND(self.defview as _);
            if !IsWindow(Some(parent)).as_bool() || !IsWindow(Some(defview)).as_bool() {
                if let Some((p, d)) = desktop_anchor() {
                    parent = p;
                    defview = d;
                    self.parent = p.0 as isize;
                    self.defview = d.0 as isize;
                    let _ = SetParent(hwnd, Some(parent));
                } else {
                    return;
                }
            }
            let cur = GetWindowLongW(hwnd, GWL_STYLE) as u32;
            let want = (cur & !WS_POPUP.0) | WS_CHILD.0 | WS_CLIPSIBLINGS.0;
            if cur != want {
                let _ = SetWindowLongW(hwnd, GWL_STYLE, want as i32);
            }
            let need_z = show || GetWindow(parent, GW_CHILD).ok() == Some(hwnd);
            if need_z {
                let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE;
                if show {
                    flags |= SWP_SHOWWINDOW;
                }
                let _ = SetWindowPos(hwnd, Some(defview), 0, 0, 0, 0, flags);
            }
        }
    }

    pub fn set_paused(&mut self, paused: bool) {
        if self.paused == paused {
            if !paused {
                self.ensure_behind(false);
            }
            return;
        }
        self.paused = paused;
        let _ = self.root.SetIsVisible(!paused);
        if paused {
            unsafe {
                let _ = SetWindowPos(
                    HWND(self.hwnd as _),
                    None,
                    0,
                    0,
                    0,
                    0,
                    SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_HIDEWINDOW,
                );
            }
        } else {
            self.ensure_behind(true);
        }
    }
}

impl Drop for LiveWall {
    fn drop(&mut self) {
        unsafe {
            let _ = DestroyWindow(HWND(self.hwnd as _));
        }
    }
}
