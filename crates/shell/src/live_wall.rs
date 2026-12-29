//! The moving wallpaper behind the icons of the desktop, and the clock on it. The movement is in
//! `smooth_compose::flow`; it stops while nobody can see the desktop.
use smooth_compose::flow::Flow;
use smooth_compose::glass::{fade, ui_color};
use smooth_compose::{Align, Gfx, Layer, TextStyle};
use smooth_core::color::Color;
use smooth_core::rect;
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
    flow: Flow,
    clock: Option<Clock>,
    /// Which picture it was made of, and the desktop it covers.
    picture: u64,
    area: (i32, i32, i32, i32),
    _target: DesktopWindowTarget,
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
        let wc = WNDCLASSW { lpfnWndProc: Some(wnd_proc), hInstance: hi.into(), lpszClassName: w!("SmoothWallpaper"), ..Default::default() };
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

/// What the clock says: the day above, the time large below.
#[derive(Clone, PartialEq)]
pub struct Face {
    pub day: String,
    pub time: String,
    /// The middle of the screen it is on, its upper edge, and its scale.
    pub at: (f32, f32),
    pub scale: f32,
}
struct Clock {
    face: Face,
    visual: SpriteVisual,
    text: Layer,
}
impl Clock {
    const SIZE: (f32, f32) = (620.0, 220.0);
    fn new(gfx: &Rc<Gfx>, face: &Face) -> Result<Clock> {
        let c = &gfx.compositor;
        let text = gfx.layer()?;
        // Glass that is lit from above.
        let g = c.CreateLinearGradientBrush()?;
        g.SetStartPoint(Vector2 { X: 0.5, Y: 0.0 })?;
        g.SetEndPoint(Vector2 { X: 0.5, Y: 1.0 })?;
        for (at, a) in [(0.0, 0.96), (0.45, 0.94), (0.9, 0.62)] {
            g.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(Color::WHITE.alpha(a)))?)?;
        }
        let b = c.CreateMaskBrush()?;
        b.SetSource(&g)?;
        b.SetMask(text.brush())?;
        let visual = c.CreateSpriteVisual()?;
        visual.SetBrush(&b)?;
        let shade = c.CreateDropShadow()?;
        shade.SetMask(text.brush())?;
        shade.SetColor(ui_color(Color { r: 0.0, g: 0.0, b: 0.10, a: 1.0 }))?;
        shade.SetOpacity(0.34)?;
        shade.SetBlurRadius(26.0 * face.scale)?;
        shade.SetOffset(Vector3 { X: 0.0, Y: 3.0 * face.scale, Z: 0.0 })?;
        visual.SetShadow(&shade)?;
        let mut clock = Clock { face: face.clone(), visual, text };
        clock.paint()?;
        Ok(clock)
    }
    fn show(&mut self, face: &Face) -> Result<()> {
        if self.face == *face && !self.text.stale() {
            return Ok(());
        }
        self.face = face.clone();
        self.paint()
    }
    fn paint(&mut self) -> Result<()> {
        let (f, (w, h)) = (&self.face, Self::SIZE);
        self.text.paint(w, h, f.scale, |p| {
            let style = |size, weight| TextStyle { size, weight, align: Align::Center, color: Color::WHITE, wrap: false };
            p.text(&f.day, rect(0.0, 4.0, w, 36.0), style(23.0, 600));
            p.text(&f.time, rect(0.0, 34.0, w, 170.0), style(138.0, 600));
        })?;
        self.visual.SetSize(Vector2 { X: w * f.scale, Y: h * f.scale })?;
        self.visual.SetOffset(Vector3 { X: (f.at.0 - w * f.scale / 2.0).round(), Y: (f.at.1 + 92.0 * f.scale).round(), Z: 0.0 })
    }
}

/// The whole desktop, over all screens.
pub fn area() -> (i32, i32, i32, i32) {
    unsafe { (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN), GetSystemMetrics(SM_CXVIRTUALSCREEN), GetSystemMetrics(SM_CYVIRTUALSCREEN)) }
}

impl LiveWall {
    pub fn new(gfx: &Rc<Gfx>, picture: &crate::jobs::Whole) -> Option<Self> {
        Self::try_new(gfx, picture).ok()
    }
    /// Whether it shows this picture.
    pub fn is(&self, picture: &crate::jobs::Whole) -> bool {
        self.picture == picture.id
    }
    /// Whether it still is on this desktop. Its window goes when Explorer does.
    pub fn stands(&self) -> bool {
        self.area == area() && unsafe { IsWindow(Some(HWND(self.hwnd as _))) }.as_bool()
    }
    pub fn clock(&mut self, gfx: &Rc<Gfx>, face: Option<Face>) {
        let done = match (face, &mut self.clock) {
            (Some(f), Some(c)) => c.show(&f),
            (Some(f), None) => Clock::new(gfx, &f).and_then(|c| {
                self.root.Children()?.InsertAtTop(&c.visual)?;
                fade(&c.visual, Some(0.0), 1.0, Duration::from_millis(700), Duration::ZERO)?;
                self.clock = Some(c);
                Ok(())
            }),
            (None, c) => c.take().map_or(Ok(()), |c| self.root.Children().and_then(|k| k.Remove(&c.visual))),
        };
        if done.is_err() {
            self.clock = None;
        }
    }

    fn try_new(gfx: &Rc<Gfx>, whole: &crate::jobs::Whole) -> Result<Self> {
        let picture = &whole.picture;
        ensure_class()?;
        let (parent, defview) = desktop_anchor().ok_or_else(|| Error::from_hresult(E_FAIL))?;
        let area = area();
        let (vx, vy, vw, vh) = area;
        if vw <= 0 || vh <= 0 {
            return Err(Error::from_hresult(E_FAIL));
        }
        let hi = unsafe { GetModuleHandleW(None)? };
        let ex = WS_EX_NOREDIRECTIONBITMAP | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE | WS_EX_TRANSPARENT;
        let hwnd = unsafe { CreateWindowExW(ex, w!("SmoothWallpaper"), w!("SmoothWallpaper"), WS_POPUP, vx, vy, vw, vh, None, None, Some(hi.into()), None)? };
        let setup = (|| -> Result<(ContainerVisual, DesktopWindowTarget, Flow)> {
            let c = &gfx.compositor;
            // Create composition target BEFORE reparenting so DWM binds the visual tree cleanly.
            let target = unsafe { c.cast::<ICompositorDesktopInterop>()?.CreateDesktopWindowTarget(hwnd, false)? };
            let root = c.CreateContainerVisual()?;
            root.SetSize(Vector2 { X: vw as f32, Y: vh as f32 })?;
            target.SetRoot(&root)?;
            let flow = Flow::new(gfx, &picture.bgra, (picture.w, picture.h), area)?;
            let v = c.CreateSpriteVisual()?;
            v.SetBrush(&c.CreateSurfaceBrushWithSurface(&flow.surface)?)?;
            v.SetSize(Vector2 { X: vw as f32, Y: vh as f32 })?;
            root.Children()?.InsertAtTop(&v)?;

            // Attach strictly behind desktop icons (SHELLDLL_DefView) as a real WS_CHILD.
            // Keeping WS_POPUP lets Windows raise it above SHELLDLL_DefView on ShowWindow, hiding desktop icons.
            // It is a child before it gets its parent: as a popup it would come to the front there, and
            // the settings, which close when something else does, would be gone after every change.
            unsafe {
                let cur = GetWindowLongW(hwnd, GWL_STYLE) as u32;
                let next = (cur & !WS_POPUP.0) | WS_CHILD.0 | WS_CLIPSIBLINGS.0;
                let _ = SetWindowLongW(hwnd, GWL_STYLE, next as i32);
                let _ = SetParent(hwnd, Some(parent));
                let _ = SetWindowPos(hwnd, Some(defview), 0, 0, vw, vh, SWP_NOACTIVATE | SWP_SHOWWINDOW | SWP_FRAMECHANGED);
            }
            Ok((root, target, flow))
        })();
        match setup {
            Ok((root, target, flow)) => {
                Ok(Self { hwnd: hwnd.0 as isize, parent: parent.0 as isize, defview: defview.0 as isize, root, flow, clock: None, picture: whole.id, area, _target: target, paused: false })
            }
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
        self.flow.rest(paused);
        let _ = self.root.SetIsVisible(!paused);
        if paused {
            unsafe {
                let _ = SetWindowPos(HWND(self.hwnd as _), None, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER | SWP_HIDEWINDOW);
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
