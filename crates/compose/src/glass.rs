//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::{rect, Rect};
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::{IReference, PropertyValue, TimeSpan};
use windows::Graphics::Effects::IGraphicsEffectSource;
use windows::UI::Composition::*;
use windows_numerics::{Vector2, Vector3};

pub fn ui_color(c: Color) -> windows::UI::Color {
    let q = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    windows::UI::Color { A: q(c.a), R: q(c.r), G: q(c.g), B: q(c.b) }
}
pub fn single(v: f32) -> Result<IReference<f32>> {
    PropertyValue::CreateSingle(v)?.cast()
}
pub fn span(d: Duration) -> TimeSpan {
    TimeSpan { Duration: (d.as_nanos() / 100) as i64 }
}

/// How the glass is made; shared by all pieces on one screen.
#[derive(Clone)]
pub enum Backdrop {
    /// What is behind the window, blurred live by the compositor.
    Live,
    /// The wallpaper, blurred once. Placed at the origin of the overlay.
    Wallpaper(CompositionBrush),
    Solid,
    /// An opaque capsule with the highlight inside the clip.
    Island,
}

#[derive(Clone)]
pub struct GlassStyle {
    pub backdrop: Backdrop,
    shadow: Option<CompositionNineGridBrush>,
    pub shadow_reach: f32,
}

impl GlassStyle {
    pub fn new(gfx: &Rc<Gfx>, backdrop: Backdrop, scale: f32, strength: f32) -> Result<GlassStyle> {
        let (reach, corner) = ((34.0 * scale).round(), (22.0 * scale).round());
        let inset = reach + corner;
        let n = (inset * 2.0) as u32 + 2;
        let px = shadow_pixels(n, reach, corner, strength);
        let layer = gfx.layer()?;
        layer.paint(n as f32, n as f32, 1.0, |p| p.raw(n, n, &px))?;
        layer.stretch()?;
        let nine = gfx.compositor.CreateNineGridBrush()?;
        nine.SetInsets(inset)?;
        nine.SetSource(layer.brush())?;
        Ok(GlassStyle { backdrop, shadow: Some(nine), shadow_reach: reach })
    }
    /// Nine-grid corners are fixed. They cannot follow a capsule whose
    /// radius changes every frame, and darken the backdrop through clear bars.
    pub fn bar(&self, capsule: bool) -> Self {
        Self { backdrop: if capsule { Backdrop::Island } else { self.backdrop.clone() }, shadow: None, shadow_reach: 0.0 }
    }
}

/// The tint is clipped by the actual animated geometry. The rim sits half a
/// physical pixel inside the same outline. Also used by the preview renderer.
pub fn bar_colors(p: &Palette, capsule: bool) -> ([Color; 3], [Color; 3]) {
    if capsule {
        // Pure black like the real one. The hairline only sets it off from dark windows.
        return ([rgb(0x000000); 3], [Color::WHITE.alpha(0.17), Color::WHITE.alpha(0.15), Color::WHITE.alpha(0.13)]);
    }
    let (top, bottom) = p.tint;
    let shine = if p.dark { 0.075 } else { 0.32 };
    let top = top.mix(Color::WHITE, shine).alpha(top.a);
    let rim = if p.dark { 0.24 } else { 0.82 };
    ([top, p.tint.0, bottom], [Color::WHITE.alpha(rim), p.rim.alpha(p.rim.a * 0.58), p.rim.alpha(p.rim.a * 0.35)])
}

fn shadow_pixels(n: u32, reach: f32, corner: f32, strength: f32) -> Vec<u8> {
    let half = n as f32 / 2.0;
    let edge = half - reach;
    let mut out = Vec::with_capacity((n * n * 4) as usize);
    for y in 0..n {
        for x in 0..n {
            let (px, py) = ((x as f32 + 0.5 - half).abs(), (y as f32 + 0.5 - half).abs());
            let (qx, qy) = (px - edge + corner, py - edge + corner);
            let d = qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - corner;
            // A wide soft fall-off plus a tight contact shadow.
            let soft = (1.0 - (d / reach + 0.12).clamp(0.0, 1.0)).powi(3) * 0.62;
            let tight = (1.0 - (d / (reach * 0.22)).clamp(0.0, 1.0)).powi(2) * 0.30;
            let a = ((soft + tight) * strength).clamp(0.0, 1.0);
            out.extend_from_slice(&[0, 0, 0, (a * 255.0).round() as u8]);
        }
    }
    out
}

/// Where a piece of glass is, in physical pixels of its overlay. `ax`/`ay` say which point of it
/// stays put while it grows: `(0.5, 1.0)` is the middle of the bottom edge.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shape {
    pub rect: Rect,
    pub radius: f32,
}

pub struct Glass {
    gfx: Rc<Gfx>,
    pub root: ContainerVisual,
    stage: ContainerVisual,
    props: CompositionPropertySet,
    backdrop: SpriteVisual,
    tint: SpriteVisual,
    shadow: SpriteVisual,
    rim: ShapeVisual,
    /// Clipped to the shape; its origin is the overlay's origin.
    pub content: ContainerVisual,
    /// Not clipped; its origin is the overlay's origin too.
    pub above: ContainerVisual,
    anchor: Cell<(f32, f32)>,
    values: RefCell<[Animated; 5]>,
    visible: Cell<bool>,
    pressed: Cell<bool>,
    lifted: Cell<f32>,
    fade_until: Cell<Option<Instant>>,
    /// Blurs what other glass of the same window shows underneath.
    frost: RefCell<Option<SpriteVisual>>,
}

const NAMES: [&HSTRING; 5] = [h!("px"), h!("py"), h!("w"), h!("h"), h!("r")];

impl Glass {
    pub fn new(gfx: &Rc<Gfx>, overlay: (f32, f32)) -> Result<Glass> {
        let c = &gfx.compositor;
        let props = c.CreatePropertySet()?;
        for n in NAMES.iter().chain(&[h!("ax"), h!("ay")]) {
            props.InsertScalar(n, 0.0)?;
        }
        let expr = |e: &HSTRING| -> Result<ExpressionAnimation> {
            let x = c.CreateExpressionAnimationWithExpression(e)?;
            x.SetReferenceParameter(h!("g"), &props)?;
            Ok(x)
        };
        const POS: &str = "Vector2(g.px - g.w * g.ax, g.py - g.h * g.ay)";
        let pos2 = expr(&HSTRING::from(POS))?;
        let pos3 = expr(&HSTRING::from("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?;
        let size = expr(h!("Vector2(g.w, g.h)"))?;
        let radius = expr(h!("Vector2(Min(g.r, g.h / 2), Min(g.r, g.h / 2))"))?;

        let geo = c.CreateRoundedRectangleGeometry()?;
        geo.StartAnimation(h!("Offset"), &pos2)?;
        geo.StartAnimation(h!("Size"), &size)?;
        geo.StartAnimation(h!("CornerRadius"), &radius)?;

        let root = c.CreateContainerVisual()?;
        let stage = c.CreateContainerVisual()?;
        let shadow = c.CreateSpriteVisual()?;
        let body = c.CreateContainerVisual()?;
        body.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        body.SetClip(&c.CreateGeometricClipWithGeometry(&geo)?)?;
        let (backdrop, tint) = (c.CreateSpriteVisual()?, c.CreateSpriteVisual()?);
        for v in [&backdrop, &tint] {
            v.StartAnimation(h!("Offset"), &pos3)?;
            v.StartAnimation(h!("Size"), &size)?;
            body.Children()?.InsertAtTop(v)?;
        }
        let content = c.CreateContainerVisual()?;
        body.Children()?.InsertAtTop(&content)?;
        let above = c.CreateContainerVisual()?;

        let rim = c.CreateShapeVisual()?;
        rim.SetSize(Vector2 { X: overlay.0, Y: overlay.1 })?;
        let line = c.CreateRoundedRectangleGeometry()?;
        line.StartAnimation(h!("Offset"), &expr(h!("Vector2(g.px - g.w * g.ax + 0.5, g.py - g.h * g.ay + 0.5)"))?)?;
        line.StartAnimation(h!("Size"), &expr(h!("Vector2(Max(g.w - 1, 0), Max(g.h - 1, 0))"))?)?;
        line.StartAnimation(h!("CornerRadius"), &expr(h!("Vector2(Min(g.r, g.h / 2) - 0.5, Min(g.r, g.h / 2) - 0.5)"))?)?;
        let shape = c.CreateSpriteShapeWithGeometry(&line)?;
        shape.SetStrokeThickness(1.0)?;
        rim.Shapes()?.Append(&shape)?;

        let stage_kids = stage.Children()?;
        stage_kids.InsertAtTop(&shadow)?;
        stage_kids.InsertAtTop(&body)?;
        stage_kids.InsertAtTop(&rim)?;
        stage_kids.InsertAtTop(&above)?;
        stage.StartAnimation(h!("CenterPoint"), &expr(h!("Vector3(g.px, g.py, 0)"))?)?;
        root.Children()?.InsertAtTop(&stage)?;
        root.SetIsVisible(false)?;
        Ok(Glass {
            gfx: gfx.clone(),
            root,
            stage,
            props,
            backdrop,
            tint,
            shadow,
            rim,
            content,
            above,
            anchor: Cell::new((0.0, 0.0)),
            values: RefCell::new([Animated::new(0.0); 5]),
            visible: Cell::new(false),
            pressed: Cell::new(false),
            lifted: Cell::new(0.0),
            fade_until: Cell::new(None),
            frost: RefCell::new(None),
        })
    }

    /// For glass that lies on other glass. The live backdrop only knows what is behind the window, so
    /// without this the text underneath would shine through. Call it before `style`.
    pub fn over(&self) -> Result<()> {
        let v = self.gfx.compositor.CreateSpriteVisual()?;
        v.StartAnimation(h!("Offset"), &self.expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
        v.StartAnimation(h!("Size"), &self.expr(h!("Vector2(g.w, g.h)"))?)?;
        self.backdrop.Parent()?.Children()?.InsertAbove(&v, &self.backdrop)?;
        self.frost.replace(Some(v));
        Ok(())
    }
    /// A formula in which `g` is the shape.
    fn expr(&self, e: &HSTRING) -> Result<ExpressionAnimation> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(e)?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        Ok(x)
    }

    pub fn style(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        // The capsule's tint is opaque. A second black pass behind the
        // antialiased edge can leave a dark fringe at fractional DPI.
        let capsule = matches!(s.backdrop, Backdrop::Island);
        self.backdrop.SetIsVisible(!capsule)?;
        match &s.backdrop {
            Backdrop::Live => {
                if let Ok(behind) = c.CreateHostBackdropBrush() {
                    // Raw blur washes colours out; put some life back.
                    let src = CompositionEffectSourceParameter::Create(h!("behind"))?;
                    let fx = Effect::saturation(src.cast::<IGraphicsEffectSource>()?, if p.dark { 1.55 } else { 1.35 });
                    let brush = c.CreateEffectFactory(&fx)?.CreateBrush()?;
                    brush.SetSourceParameter(h!("behind"), &behind)?;
                    self.backdrop.SetBrush(&brush)?;
                } else {
                    self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?;
                }
            }
            Backdrop::Wallpaper(b) => self.backdrop.SetBrush(b)?,
            Backdrop::Solid => self.backdrop.SetBrush(&c.CreateColorBrushWithColor(ui_color(p.solid))?)?,
            Backdrop::Island => {}
        }
        if let Some(f) = &*self.frost.borrow() {
            let live = matches!(s.backdrop, Backdrop::Live);
            if live {
                let src = CompositionEffectSourceParameter::Create(h!("below"))?;
                let brush = c.CreateEffectFactory(&Effect::blur(src.cast::<IGraphicsEffectSource>()?, s.shadow_reach * 0.6))?.CreateBrush()?;
                brush.SetSourceParameter(h!("below"), &c.CreateBackdropBrush()?)?;
                f.SetBrush(&brush)?;
            }
            f.SetIsVisible(live)?;
        }
        // The wallpaper is drawn as if the sprite were the whole screen.
        let expr = |e: &HSTRING| self.expr(e);
        if let Backdrop::Wallpaper(_) = s.backdrop {
            self.backdrop.StopAnimation(h!("Offset"))?;
            self.backdrop.StopAnimation(h!("Size"))?;
            self.backdrop.SetOffset(Vector3::default())?;
            self.backdrop.SetSize(self.rim.Size()?)?;
        } else {
            self.backdrop.StartAnimation(h!("Offset"), &expr(h!("Vector3(g.px - g.w * g.ax, g.py - g.h * g.ay, 0)"))?)?;
            self.backdrop.StartAnimation(h!("Size"), &expr(h!("Vector2(g.w, g.h)"))?)?;
        }
        let gradient = |colors: [Color; 3], middle: f32| -> Result<CompositionLinearGradientBrush> {
            let b = c.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            let stops = b.ColorStops()?;
            for (at, col) in [0.0, middle, 1.0].into_iter().zip(colors) {
                stops.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
            }
            Ok(b)
        };
        let (colors, rim) =
            if s.shadow.is_none() { bar_colors(p, capsule) } else { ([p.tint.0, p.tint.0.mix(p.tint.1, 0.5), p.tint.1], [p.rim, p.rim.alpha(p.rim.a * 0.65), p.rim.alpha(p.rim.a * 0.3)]) };
        self.tint.SetBrush(&gradient(colors, if s.shadow.is_none() { 0.36 } else { 0.5 })?)?;
        let rim_shape = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        rim_shape.SetStrokeThickness(1.0)?;
        rim_shape.SetStrokeBrush(&gradient(rim, 0.5)?)?;

        self.shadow.SetIsVisible(s.shadow.is_some())?;
        if let Some(brush) = &s.shadow {
            self.shadow.SetBrush(brush)?;
            let r = s.shadow_reach;
            let y_off = (r * 0.18).round();
            self.shadow.StartAnimation(h!("Offset"), &expr(&HSTRING::from(format!("Vector3(g.px - g.w * g.ax - {r}, g.py - g.h * g.ay - {r} + {y_off}, 0)")))?)?;
            self.shadow.StartAnimation(h!("Size"), &expr(&HSTRING::from(format!("Vector2(g.w + {}, g.h + {})", r * 2.0, r * 2.0)))?)?;
        } else {
            self.shadow.StopAnimation(h!("Offset"))?;
            self.shadow.StopAnimation(h!("Size"))?;
        }
        Ok(())
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        self.rim.SetSize(s)?;
        self.content.Parent()?.cast::<Visual>()?.SetSize(s)
    }

    /// Tie content of size `w`×`h` to the resting point: while the glass grows from its bottom
    /// edge the content stays on that edge and is only uncovered.
    pub fn pin(&self, v: &ContainerVisual, w: f32, h: f32) -> Result<()> {
        v.SetSize(Vector2 { X: w, Y: h })?;
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(&HSTRING::from(format!("Vector3(g.px - {w} * g.ax, g.py - {h} * g.ay, 0)")))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("Offset"), &x)
    }

    fn numbers(&self, s: Shape) -> [f32; 5] {
        let (ax, ay) = self.anchor.get();
        [s.rect.x + s.rect.w * ax, s.rect.y + s.rect.h * ay, s.rect.w, s.rect.h, s.radius]
    }

    /// Change the resting point without moving anything.
    pub fn set_anchor(&self, ax: f32, ay: f32) -> Result<()> {
        if self.anchor.get() == (ax, ay) {
            return Ok(());
        }
        let now = Instant::now();
        let shape = self.shape(now);
        self.anchor.set((ax, ay));
        self.props.InsertScalar(h!("ax"), ax)?;
        self.props.InsertScalar(h!("ay"), ay)?;
        self.move_to(shape, None)
    }

    /// Head for a shape. `None` jumps there.
    pub fn move_to(&self, s: Shape, spring: Option<Spring>) -> Result<()> {
        let now = Instant::now();
        let target = self.numbers(s);
        let mut vals = self.values.borrow_mut();
        for (i, a) in vals.iter_mut().enumerate() {
            if a.target() == target[i] && (spring.is_some() || a.settled(now)) {
                continue;
            }
            drive(&self.gfx.compositor, &self.props, NAMES[i], a, target[i], spring, now)?;
        }
        Ok(())
    }
    /// Where it is on screen right now.
    pub fn shape(&self, now: Instant) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].value(now));
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn target(&self) -> Shape {
        let v = self.values.borrow();
        let [px, py, w, h, r] = [0, 1, 2, 3, 4].map(|i| v[i].target());
        let (ax, ay) = self.anchor.get();
        Shape { rect: rect(px - w * ax, py - h * ay, w, h), radius: r }
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    pub fn visible(&self) -> bool {
        self.visible.get()
    }
    pub fn show(&self) -> Result<()> {
        self.visible.set(true);
        self.fade_until.set(None);
        self.root.SetIsVisible(true)?;
        fade(&self.root, None, 1.0, Duration::ZERO, Duration::ZERO)?;
        scale(&self.root, None, 1.0, None, Duration::ZERO)
    }
    pub fn hide(&self) -> Result<()> {
        self.visible.set(false);
        self.fade_until.set(None);
        self.root.SetIsVisible(false)
    }
    /// Give way a little under the finger.
    pub fn press(&self, down: bool, on: Option<Spring>) -> Result<()> {
        if self.pressed.replace(down) == down {
            return Ok(());
        }
        let r = self.target().rect;
        let (_, ay) = self.anchor.get();
        let cy = if ay == 0.0 { r.y + r.h * 0.25 } else { r.cy() };
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: cy, Z: 0.0 })?;
        scale(&self.root, None, if down { 0.955 } else { 1.0 }, on, Duration::ZERO)
    }
    /// Rise towards the pointer by `dy` pixels; 0 to lie down again.
    pub fn lift(&self, dy: f32, on: Option<Spring>) -> Result<()> {
        if self.lifted.replace(dy) == dy {
            return Ok(());
        }
        go(&self.root, h!("Offset.Y"), None, dy, on, Duration::ZERO)
    }
    /// Anisotropic jelly squash-and-stretch impulse used by Apple's Dynamic Island morphing.
    /// Runs on `stage` so it never fights hover/press/pop animations on `root`.
    pub fn jelly(&self, on: Option<Spring>, expand: bool, strength: f32) -> Result<()> {
        let Some(s) = on else { return Ok(()) };
        let (vx, vy) = if expand { (0.52 * strength, -0.34 * strength) } else { (-0.44 * strength, 0.28 * strength) };
        impulse(&self.stage, h!("Scale.X"), 1.0, vx, Some(s))?;
        impulse(&self.stage, h!("Scale.Y"), 1.0, vy, Some(s))
    }
    /// Subtle hover breathing scale for the Dynamic Island capsule.
    pub fn hover_scale(&self, factor: f32, on: Option<Spring>) -> Result<()> {
        let r = self.target().rect;
        let (_, ay) = self.anchor.get();
        let cy = if ay == 0.0 { r.y + r.h * 0.25 } else { r.cy() };
        self.root.SetCenterPoint(Vector3 { X: r.cx(), Y: cy, Z: 0.0 })?;
        scale(&self.root, None, factor, on, Duration::ZERO)
    }
    /// The point that stays while the glass grows, for expressions about it.
    pub(crate) fn rest(&self, v: &Visual) -> Result<()> {
        let x = self.gfx.compositor.CreateExpressionAnimationWithExpression(h!("Vector3(g.px, g.py, 0)"))?;
        x.SetReferenceParameter(h!("g"), &self.props)?;
        v.StartAnimation(h!("CenterPoint"), &x)
    }
    pub fn anchor(&self) -> (f32, f32) {
        self.anchor.get()
    }
    /// Fade and scale in from the point nearest its owner.
    pub fn pop_in(&self, from: (f32, f32), time: Duration, spring: Option<Spring>) -> Result<()> {
        self.show()?;
        if time.is_zero() {
            return Ok(());
        }
        self.root.SetCenterPoint(Vector3 { X: from.0, Y: from.1, Z: 0.0 })?;
        fade(&self.root, Some(0.0), 1.0, time, Duration::ZERO)?;
        if spring.is_some() {
            scale(&self.root, Some(0.90), 1.0, spring, Duration::ZERO)
        } else {
            zoom(&self.root, Some(0.92), 1.0, time)
        }
    }
    pub fn pop_out(&self, time: Duration) -> Result<()> {
        if time.is_zero() || !self.visible() {
            return self.hide();
        }
        self.visible.set(false);
        self.fade_until.set(Some(Instant::now() + time));
        fade_close(&self.root, None, 0.0, time, Duration::ZERO)?;
        zoom(&self.root, None, 0.92, time)
    }
    /// On its way out, but still to be seen.
    pub fn leaving(&self) -> bool {
        self.fade_until.get().is_some()
    }
    /// Finish a `pop_out`. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        match self.fade_until.get() {
            Some(t) if now >= t => self.hide().map(|_| None),
            other => Ok(other),
        }
    }
}

/// Run one number on a spring in the compositor, starting from where it is and how fast it moves.
pub fn drive(c: &Compositor, props: &CompositionPropertySet, name: &HSTRING, a: &mut Animated, target: f32, spring: Option<Spring>, now: Instant) -> Result<()> {
    let from = a.value(now);
    let v = a.go(now, target, spring);
    match spring {
        Some(s) if !a.settled(now) => {
            let x = c.CreateSpringScalarAnimation()?;
            x.SetDampingRatio(s.zeta)?;
            x.SetPeriod(span(s.period()))?;
            x.SetInitialValue(&single(from)?)?;
            x.SetInitialVelocity(v)?;
            x.SetFinalValue(&single(target)?)?;
            props.StartAnimation(name, &x)
        }
        _ => {
            props.InsertScalar(name, target)?;
            put(props, name, target)
        }
    }
}

pub fn fade(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_with(v, from, to, time, delay, ease)
}

pub fn fade_close(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration) -> Result<()> {
    fade_with(v, from, to, time, delay, ease_close)
}

fn fade_with(v: &impl Interface, from: Option<f32>, to: f32, time: Duration, delay: Duration, curve: fn(&Compositor) -> Result<CubicBezierEasingFunction>) -> Result<()> {
    let v: Visual = v.cast()?;
    if time.is_zero() {
        v.SetOpacity(to)?;
        return put(&v, h!("Opacity"), to);
    }
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &curve(&c)?)?;
    a.SetDuration(span(time))?;
    if !delay.is_zero() {
        a.SetDelayTime(span(delay))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    v.StartAnimation(h!("Opacity"), &a)
}

/// Apply a velocity impulse on a spring without forcing an initial jump.
pub fn impulse(o: &impl Interface, name: &HSTRING, to: f32, velocity: f32, on: Option<Spring>) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    let Some(s) = on else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    a.SetInitialVelocity(velocity)?;
    o.StartAnimation(name, &a)
}

/// Both sides of a visual's size, each animated on its own: other movements touch only one of them.
const SIDES: [&HSTRING; 2] = [h!("Scale.X"), h!("Scale.Y")];

pub fn zoom(v: &impl Interface, from: Option<f32>, to: f32, time: Duration) -> Result<()> {
    let v: Visual = v.cast()?;
    let c = v.Compositor()?;
    let a = c.CreateScalarKeyFrameAnimation()?;
    if let Some(f) = from {
        a.InsertKeyFrame(0.0, f)?;
    }
    a.InsertKeyFrameWithEasingFunction(1.0, to, &ease(&c)?)?;
    a.SetDuration(span(time.max(Duration::from_millis(1))))?;
    SIDES.iter().try_for_each(|n| v.StartAnimation(n, &a))
}

/// Set one number of something that may be moving, at once. An animation surely takes the place of
/// the one before. A value set after stopping that one can get lost, because the compositor skips
/// what it believes to be there already and does not know where the animation has got to.
pub fn put(o: &impl Interface, name: &HSTRING, v: f32) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let a = o.Compositor()?.CreateScalarKeyFrameAnimation()?;
    a.InsertKeyFrame(0.0, v)?;
    a.InsertKeyFrame(1.0, v)?;
    a.SetDuration(span(Duration::from_millis(1)))?;
    o.StartAnimation(name, &a)
}

/// Send one number of something to a value: on a spring that starts from where it is, as fast as it
/// moves, or from `from`; without a spring at once. It sets out `after` a while.
pub fn go(o: &impl Interface, name: &HSTRING, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    let o: CompositionObject = o.cast()?;
    let c = o.Compositor()?;
    // A spring without a way to go would not even start, and leave everything as it is.
    let Some(s) = on.filter(|_| from != Some(to)) else {
        return put(&o, name, to);
    };
    let a = c.CreateSpringScalarAnimation()?;
    a.SetDampingRatio(s.zeta)?;
    a.SetPeriod(span(s.period()))?;
    a.SetFinalValue(&single(to)?)?;
    if let Some(f) = from {
        a.SetInitialValue(&single(f)?)?;
    }
    if !after.is_zero() {
        a.SetDelayTime(span(after))?;
        a.SetDelayBehavior(AnimationDelayBehavior::SetInitialValueBeforeDelay)?;
    }
    o.StartAnimation(name, &a)
}
pub fn scale(v: &impl Interface, from: Option<f32>, to: f32, on: Option<Spring>, after: Duration) -> Result<()> {
    SIDES.iter().try_for_each(|n| go(v, n, from, to, on, after))
}

/// Quick start, long soft landing.
pub fn ease(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.16, Y: 1.0 }, Vector2 { X: 0.3, Y: 1.0 })
}

/// Progressive fade-out curve: stays crisp at the start, then melts away cleanly.
pub fn ease_close(c: &Compositor) -> Result<CubicBezierEasingFunction> {
    c.CreateCubicBezierEasingFunction(Vector2 { X: 0.4, Y: 0.0 }, Vector2 { X: 0.85, Y: 1.0 })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bars_keep_the_user_tint_and_capsules_stay_opaque() {
        for dark in [true, false] {
            let p = Palette::new(dark, rgb(0x6366f1), 0.62);
            let panel = GlassStyle { backdrop: Backdrop::Live, shadow: None, shadow_reach: 34.0 };
            for capsule in [true, false] {
                let bar = panel.bar(capsule);
                assert!(bar.shadow.is_none());
                assert_eq!(bar.shadow_reach, 0.0);
                assert_eq!(matches!(bar.backdrop, Backdrop::Island), capsule);
                let (tint, rim) = bar_colors(&p, capsule);
                assert!(rim[0].a > rim[1].a && rim[1].a > rim[2].a);
                if capsule {
                    assert!(tint.iter().all(|c| c.a == 1.0 && c.contrast(Color::WHITE) > 10.0));
                } else {
                    assert_eq!((tint[0].a, tint[1], tint[2]), (p.tint.0.a, p.tint.0, p.tint.1));
                }
            }
        }
    }
}
