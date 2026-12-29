//! A piece of glass: backdrop, tint, rim, shadow and content that all follow one shape.
//!
//! The shape is five numbers in one property set. Springs run on those numbers inside the
//! compositor, and everything else is an expression of them, so no part can lag behind another.
use crate::effect::Effect;
use crate::gfx::Gfx;
use crate::sparkle::SparkleSurface;
use smooth_motion::{Animated, Spring};
use smooth_shapes::color::{rgb, Color, Palette};
use smooth_shapes::sparkle::SparkleLook;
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
    /// Bright, thick edges that bend what is behind them.
    liquid: bool,
    scale: f32,
    /// The colour of the capsule, if it is not black.
    tone: Option<Color>,
    /// Active Sparkle visual engine (gradients, animations, topographic contours, cursor reaction).
    pub sparkle: Option<SparkleLook>,
}

/// How much of the chosen tint is left: liquid glass is clearer.
pub fn tint(strength: f32, liquid: bool) -> f32 {
    strength * if liquid { 0.54 } else { 1.0 }
}
/// The layers of a liquid edge from the outside in: how far inside the outline each begins, and by
/// how much it shifts the picture behind it. In units of the interface.
pub const BENDS: [(f32, f32); 4] = [(0.0, 20.0), (2.5, 12.0), (5.0, 6.0), (8.0, 0.0)];
/// Light runs along a liquid rim: strong at the top left, weaker where it leaves at the bottom right.
pub fn liquid_rim(dark: bool) -> [(f32, Color); 5] {
    let k = if dark { 1.0 } else { 1.15 };
    [(0.0, 0.78), (0.26, 0.20), (0.5, 0.10), (0.76, 0.20), (1.0, 0.52)].map(|(at, a)| (at, Color::WHITE.alpha(a * k)))
}
/// Liquid rim tuned to a palette: tinted softly when a Sparkle theme is active.
pub fn liquid_rim_for(p: &Palette) -> [(f32, Color); 5] {
    if p.capsule.is_none() {
        return liquid_rim(p.dark);
    }
    let tint = Color::WHITE.mix(p.rim.alpha(1.0), 0.55);
    [(0.0, 0.84), (0.26, 0.28), (0.5, 0.14), (0.76, 0.28), (1.0, 0.62)].map(|(at, a)| (at, tint.alpha(a)))
}
/// The glow inside the rim that makes the glass look thick: from top to bottom.
pub const DEPTH: [f32; 3] = [0.17, 0.02, 0.09];
/// Width of that glow.
pub const THICK: f32 = 4.0;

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
        Ok(GlassStyle { backdrop, shadow: Some(nine), shadow_reach: reach, liquid: false, scale, tone: None, sparkle: None })
    }
    pub fn toned(self, tone: Option<Color>) -> Self {
        Self { tone, ..self }
    }
    pub fn liquid(self, liquid: bool) -> Self {
        Self { liquid, ..self }
    }
    pub fn sparkle(self, sparkle: Option<SparkleLook>) -> Self {
        Self { sparkle, ..self }
    }
    /// Nine-grid corners are fixed. They cannot follow a capsule whose
    /// radius changes every frame, and darken the backdrop through clear bars.
    pub fn bar(&self, capsule: bool) -> Self {
        Self {
            backdrop: if capsule { Backdrop::Island } else { self.backdrop.clone() },
            shadow: None,
            shadow_reach: 0.0,
            liquid: self.liquid && !capsule,
            scale: self.scale,
            tone: None,
            sparkle: self.sparkle.clone(),
        }
    }
}

/// The tint is clipped by the actual animated geometry. The rim sits half a
/// physical pixel inside the same outline. Also used by the preview renderer.
pub fn bar_colors(p: &Palette, capsule: bool, tone: Option<Color>) -> ([Color; 3], [Color; 3]) {
    if let Some(t) = tone.filter(|_| capsule) {
        return ([t.mix(Color::WHITE, 0.035), t, t.mix(Color::BLACK, 0.12)], [Color::WHITE.alpha(0.24), Color::WHITE.alpha(0.16), Color::WHITE.alpha(0.13)]);
    }
    if capsule {
        if let Some(cap) = p.capsule {
            let rim = p.rim.alpha(1.0).mix(Color::WHITE, 0.35);
            return ([cap.mix(Color::WHITE, 0.045), cap, cap.mix(Color::BLACK, 0.25)], [rim.alpha(0.32), rim.alpha(0.22), rim.alpha(0.16)]);
        }
        // Pure black like the real one. The hairline only sets it off from dark windows.
        return ([rgb(0x000000); 3], [Color::WHITE.alpha(0.17), Color::WHITE.alpha(0.15), Color::WHITE.alpha(0.13)]);
    }
    let (top, bottom) = p.tint;
    let shine = if p.dark { 0.075 } else { 0.32 };
    let top = top.mix(Color::WHITE, shine).alpha(top.a);
    if p.capsule.is_some() {
        let rim = p.rim.alpha(1.0).mix(Color::WHITE, 0.35);
        return ([top, p.tint.0, bottom], [rim.alpha(0.45), p.rim.alpha(p.rim.a * 0.72), p.rim.alpha(p.rim.a * 0.45)]);
    }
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

#[derive(Clone)]
struct SparkleCfg {
    look: SparkleLook,
    capsule: bool,
    tone: Option<Color>,
    scale: f32,
    liquid: bool,
    bar: bool,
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
    /// The parts only liquid glass has, inside the clip.
    lens: RefCell<Vec<Visual>>,
    /// What the capsule looked like last, to fade from there.
    capsule: Cell<Option<([Color; 3], Option<Color>)>>,
    /// Active Sparkle renderer (lazily allocated only when Sparkle is enabled).
    sparkle: RefCell<Option<SparkleSurface>>,
    sparkle_cfg: RefCell<Option<SparkleCfg>>,
    sparkle_paused: Cell<bool>,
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
            lens: RefCell::new(vec![]),
            capsule: Cell::new(None),
            sparkle: RefCell::new(None),
            sparkle_cfg: RefCell::new(None),
            sparkle_paused: Cell::new(false),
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
        self.style_in(s, p, Duration::from_millis(320))
    }
    /// Like `style`, with a change of colour taking `time`: zero, and it is at once.
    pub fn style_in(&self, s: &GlassStyle, p: &Palette, time: Duration) -> Result<()> {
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
        self.bend(s, p)?;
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
            if s.shadow.is_none() { bar_colors(p, capsule, s.tone) } else { ([p.tint.0, p.tint.0.mix(p.tint.1, 0.5), p.tint.1], [p.rim, p.rim.alpha(p.rim.a * 0.65), p.rim.alpha(p.rim.a * 0.3)]) };
        let fill = gradient(colors, if s.shadow.is_none() { 0.36 } else { 0.5 })?;
        let was = self.capsule.replace(capsule.then_some((colors, s.tone)));
        // A change of colour glides, from where the stops are now, so that one in the middle goes on from there.
        let glide = Some(time).filter(|t| !t.is_zero()).filter(|_| capsule && was.is_some_and(|w| w.0 != colors));
        if let Some(sp) = s.sparkle.clone().filter(SparkleLook::active) {
            let mut slot = self.sparkle.borrow_mut();
            if slot.is_none() {
                *slot = Some(SparkleSurface::new(&self.gfx)?);
            }
            let surf = slot.as_mut().unwrap();
            surf.mark_dirty();
            self.tint.SetBrush(surf.layer.brush())?;
            let logical = self.logical_size(s.scale);
            let _ = surf.step(&sp, capsule, s.tone, logical, s.scale, Instant::now(), true);
            *self.sparkle_cfg.borrow_mut() = Some(SparkleCfg { look: sp, capsule, tone: s.tone, scale: s.scale, liquid: s.liquid, bar: s.shadow.is_none() });
        } else {
            *self.sparkle.borrow_mut() = None;
            *self.sparkle_cfg.borrow_mut() = None;
            let moved = match (glide, self.tint.Brush().ok()) {
                (Some(t), Some(b)) => tween(c, &b, &colors, t)?,
                _ => false,
            };
            if !moved {
                self.tint.SetBrush(&fill)?;
            }
        }
        let rim_shape = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        rim_shape.SetStrokeThickness(1.0)?;
        if s.liquid {
            let b = c.CreateLinearGradientBrush()?;
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
            for (at, col) in liquid_rim_for(p) {
                b.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
            }
            rim_shape.SetStrokeBrush(&b)?;
        } else {
            // The rim glides with the tint: a new brush would jump.
            let moved = match (glide, rim_shape.StrokeBrush().ok()) {
                (Some(t), Some(b)) => tween(c, &b, &rim, t)?,
                _ => false,
            };
            if !moved {
                rim_shape.SetStrokeBrush(&gradient(rim, 0.5)?)?;
            }
        }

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

    /// Build what liquid glass has besides the usual, or take it away. The picture behind is there
    /// several times, each a little further in and shifted less, so it curves towards the edge.
    fn bend(&self, s: &GlassStyle, p: &Palette) -> Result<()> {
        let c = &self.gfx.compositor;
        let kids = self.tint.Parent()?.Children()?;
        for v in self.lens.borrow_mut().drain(..) {
            kids.Remove(&v)?;
        }
        if !s.liquid {
            return Ok(());
        }
        let size = self.rim.Size()?;
        let inside = |by: f32| -> Result<CompositionRoundedRectangleGeometry> {
            let geo = c.CreateRoundedRectangleGeometry()?;
            geo.StartAnimation(h!("Offset"), &self.expr(&HSTRING::from(format!("Vector2(g.px - g.w * g.ax + {by}, g.py - g.h * g.ay + {by})")))?)?;
            geo.StartAnimation(h!("Size"), &self.expr(&HSTRING::from(format!("Vector2(Max(g.w - {0}, 0), Max(g.h - {0}, 0))", by * 2.0)))?)?;
            geo.StartAnimation(h!("CornerRadius"), &self.expr(&HSTRING::from(format!("Vector2(Max(Min(g.r, g.h / 2) - {by}, 0), Max(Min(g.r, g.h / 2) - {by}, 0))")))?)?;
            Ok(geo)
        };
        let mut lens = self.lens.borrow_mut();
        if let Backdrop::Wallpaper(b) = &s.backdrop {
            for (by, shift) in BENDS {
                let (ring, wall) = (c.CreateContainerVisual()?, c.CreateSpriteVisual()?);
                ring.SetSize(size)?;
                ring.SetClip(&c.CreateGeometricClipWithGeometry(&inside(by * s.scale)?)?)?;
                wall.SetSize(size)?;
                wall.SetBrush(b)?;
                if shift > 0.0 {
                    let d = shift * s.scale * 2.0;
                    wall.StartAnimation(h!("CenterPoint"), &self.expr(h!("Vector3(g.px + g.w * (0.5 - g.ax), g.py + g.h * (0.5 - g.ay), 0)"))?)?;
                    wall.StartAnimation(h!("Scale"), &self.expr(&HSTRING::from(format!("Vector3(g.w / (g.w + {d}), g.h / (g.h + {d}), 1)")))?)?;
                }
                ring.Children()?.InsertAtTop(&wall)?;
                kids.InsertBelow(&ring, &self.tint)?;
                lens.push(ring.cast()?);
            }
        }
        let glow = c.CreateShapeVisual()?;
        glow.SetSize(size)?;
        let thick = THICK * s.scale;
        let shape = c.CreateSpriteShapeWithGeometry(&inside(thick / 2.0)?)?;
        shape.SetStrokeThickness(thick)?;
        let light = c.CreateLinearGradientBrush()?;
        light.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
        light.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
        for (at, a) in [0.0, 0.5, 1.0].into_iter().zip(DEPTH) {
            light.ColorStops()?.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(Color::WHITE.alpha(a * if p.dark { 1.0 } else { 2.0 })))?)?;
        }
        shape.SetStrokeBrush(&light)?;
        glow.Shapes()?.Append(&shape)?;
        kids.InsertAbove(&glow, &self.tint)?;
        lens.push(glow.cast()?);
        Ok(())
    }

    pub fn resize_overlay(&self, w: f32, h: f32) -> Result<()> {
        let s = Vector2 { X: w, Y: h };
        for v in self.lens.borrow().iter() {
            v.SetSize(s)?;
            if let Ok(ring) = v.cast::<ContainerVisual>() {
                for wall in ring.Children()? {
                    wall.SetSize(s)?;
                }
            }
        }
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
        drop(vals);
        if let (Some(surf), Some(cfg)) = (self.sparkle.borrow_mut().as_mut(), self.sparkle_cfg.borrow().as_ref()) {
            let logical = (s.rect.w / cfg.scale.max(0.5), s.rect.h / cfg.scale.max(0.5));
            let _ = surf.step(&cfg.look, cfg.capsule, cfg.tone, logical, cfg.scale, now, false);
        }
        Ok(())
    }
    fn logical_size(&self, scale: f32) -> (f32, f32) {
        let r = self.target().rect;
        let k = scale.max(0.5);
        (r.w / k, r.h / k)
    }
    pub fn sparkle_pointer(&self, local: Option<(f32, f32)>) {
        if let Some(surf) = self.sparkle.borrow_mut().as_mut() {
            surf.pointer(local);
        }
    }
    pub fn sparkle_click(&self, local: (f32, f32), now: Instant) {
        if let Some(surf) = self.sparkle.borrow_mut().as_mut() {
            surf.click(local, now);
        }
    }
    pub fn set_sparkle_paused(&self, paused: bool) {
        self.sparkle_paused.set(paused);
    }
    /// Put what has arrived where it belongs once more. A spring that runs while the screen is off can get
    /// stuck on its way, and nothing tells.
    pub fn settle(&self) -> Result<()> {
        let now = Instant::now();
        for (a, name) in self.values.borrow_mut().iter_mut().zip(NAMES) {
            if a.settled(now) {
                let to = a.target();
                drive(&self.gfx.compositor, &self.props, name, a, to, None, now)?;
            }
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
    /// How long until nothing of it is more than a pixel from where it belongs.
    pub fn left(&self, now: Instant) -> Duration {
        self.values.borrow().iter().map(|v| v.left(now, 1.0)).max().unwrap_or_default()
    }
    pub fn settled(&self, now: Instant) -> bool {
        self.values.borrow().iter().all(|v| v.settled(now))
    }
    /// The colour of the capsule, if it is one and not black.
    pub fn tone(&self) -> Option<Color> {
        self.capsule.get().and_then(|c| c.1)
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
    /// Finish a `pop_out` and advance Sparkle animations if active. Returns when to call again.
    pub fn tick(&self, now: Instant) -> Result<Option<Instant>> {
        let fade_next = match self.fade_until.get() {
            Some(t) if now >= t => {
                self.hide()?;
                None
            }
            other => other,
        };
        let sparkle_next = if (self.visible() || self.leaving()) && !self.sparkle_paused.get() {
            let cfg = self.sparkle_cfg.borrow();
            let mut slot = self.sparkle.borrow_mut();
            if let (Some(surf), Some(cfg)) = (slot.as_mut(), cfg.as_ref()) {
                let logical = self.logical_size(cfg.scale);
                let (next, cycle, painted) = surf.step(&cfg.look, cfg.capsule, cfg.tone, logical, cfg.scale, now, false)?;
                if painted && cfg.look.animating_fade() {
                    let line = if cycle.holding { cycle.from.tokens().line } else { cycle.from.tokens().line.mix(cycle.to.tokens().line, cycle.u) };
                    let _ = self.update_sparkle_rim(line, cfg.liquid, cfg.bar, cfg.capsule);
                }
                next
            } else {
                None
            }
        } else {
            None
        };
        Ok(fade_next.into_iter().chain(sparkle_next).min())
    }
    fn update_sparkle_rim(&self, line: Color, liquid: bool, bar: bool, capsule: bool) -> Result<()> {
        let c = &self.gfx.compositor;
        let rim_shape = self.rim.Shapes()?.GetAt(0)?.cast::<CompositionSpriteShape>()?;
        let b = c.CreateLinearGradientBrush()?;
        let stops = b.ColorStops()?;
        if liquid {
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 1.0, Y: 1.0 })?;
            let tint = Color::WHITE.mix(line, 0.55);
            for (at, a) in [(0.0, 0.84), (0.26, 0.28), (0.5, 0.14), (0.76, 0.28), (1.0, 0.62)] {
                stops.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(tint.alpha(a)))?)?;
            }
        } else {
            b.SetStartPoint(Vector2 { X: 0.0, Y: 0.0 })?;
            b.SetEndPoint(Vector2 { X: 0.0, Y: 1.0 })?;
            let hi = line.mix(Color::WHITE, 0.35);
            let cols = if capsule {
                [hi.alpha(0.32), hi.alpha(0.22), hi.alpha(0.16)]
            } else if bar {
                [hi.alpha(0.45), line.alpha(0.30), line.alpha(0.19)]
            } else {
                [line.alpha(0.42), line.alpha(0.27), line.alpha(0.13)]
            };
            for (at, col) in [0.0, 0.5, 1.0].into_iter().zip(cols) {
                stops.Append(&c.CreateColorGradientStopWithOffsetAndColor(at, ui_color(col))?)?;
            }
        }
        rim_shape.SetStrokeBrush(&b)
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

/// Send the stops of a gradient to new colours over `time`, from where they are now. False when the
/// brush is not a gradient with as many stops: the caller makes a new one.
fn tween(c: &Compositor, brush: &CompositionBrush, colors: &[Color], time: Duration) -> Result<bool> {
    let Ok(lg) = brush.cast::<CompositionLinearGradientBrush>() else { return Ok(false) };
    let stops = lg.ColorStops()?;
    if stops.Size()? as usize != colors.len() {
        return Ok(false);
    }
    for (stop, col) in stops.into_iter().zip(colors) {
        // No key frame at the start: it goes on from the colour it has, even in the middle of a glide.
        let a = c.CreateColorKeyFrameAnimation()?;
        a.InsertKeyFrameWithEasingFunction(1.0, ui_color(*col), &ease(c)?)?;
        a.SetDuration(span(time))?;
        stop.StartAnimation(h!("Color"), &a)?;
    }
    Ok(true)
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
            let panel = GlassStyle { backdrop: Backdrop::Live, shadow: None, shadow_reach: 34.0, liquid: true, scale: 1.0, tone: None, sparkle: None };
            for capsule in [true, false] {
                let bar = panel.bar(capsule);
                assert!(bar.shadow.is_none());
                assert_eq!(bar.shadow_reach, 0.0);
                assert_eq!(bar.liquid, !capsule);
                assert_eq!(matches!(bar.backdrop, Backdrop::Island), capsule);
                let (tint, rim) = bar_colors(&p, capsule, None);
                assert!(rim[0].a > rim[1].a && rim[1].a > rim[2].a);
                if capsule {
                    assert!(tint.iter().all(|c| c.a == 1.0 && c.contrast(Color::WHITE) > 10.0));
                } else {
                    assert_eq!((tint[0].a, tint[1], tint[2]), (p.tint.0.a, p.tint.0, p.tint.1));
                }
            }
        }
        let sp = Palette::sparkle(rgb(0x092870), rgb(0x040d2b), rgb(0x061945), rgb(0xdcecff), rgb(0x508eff), rgb(0x80baff), 0.34);
        let (cap_tint, cap_rim) = bar_colors(&sp, true, None);
        assert!(cap_tint.iter().all(|c| c.a == 1.0 && c.contrast(Color::WHITE) > 10.0));
        assert!(cap_rim[0].a > cap_rim[1].a && cap_rim[1].a > cap_rim[2].a);
        let rim = liquid_rim_for(&sp);
        assert!(rim[0].1.b > rim[0].1.r, "lapis liquid rim keeps a cool tint");
    }

    /// The real compositor checks every formula, and nothing is shown for it.
    #[test]
    fn the_compositor_takes_liquid_glass() -> Result<()> {
        use windows::Win32::System::WinRT::*;
        let _queue = unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?
        };
        let gfx = Gfx::new()?;
        let p = Palette::new(true, rgb(0x6366f1), 0.4);
        let wall = gfx.layer()?;
        wall.paint(16.0, 9.0, 1.0, |p| p.fill(p.area(), 0.0, Color::WHITE))?;
        let glass = Glass::new(&gfx, (1920.0, 1080.0))?;
        for (backdrop, parts) in [(Backdrop::Wallpaper(wall.brush().cast()?), BENDS.len() + 1), (Backdrop::Live, 1), (Backdrop::Solid, 1)] {
            let style = GlassStyle::new(&gfx, backdrop, 1.25, 1.0)?.liquid(true);
            glass.style(&style.bar(false), &p)?;
            assert_eq!(glass.lens.borrow().len(), parts);
            glass.resize_overlay(1280.0, 720.0)?;
            glass.style(&style.bar(true), &p)?;
            assert!(glass.lens.borrow().is_empty());
            glass.style(&style.bar(true).toned(Some(rgb(0x202024))), &p)?;
            assert_eq!(glass.tone(), Some(rgb(0x202024)));
        }
        glass.move_to(Shape { rect: rect(10.0, 10.0, 300.0, 48.0), radius: 24.0 }, Some(Spring::new(20.0, 0.8)))
    }

    #[test]
    fn the_compositor_takes_sparkle_glass() -> Result<()> {
        use smooth_shapes::sparkle::{SparkleColor, SparkleLook};
        use windows::Win32::System::WinRT::*;
        let _queue = unsafe {
            let _ = RoInitialize(RO_INIT_SINGLETHREADED);
            CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })?
        };
        let gfx = Gfx::new()?;
        let look = SparkleLook {
            colors: vec![SparkleColor::Lapis, SparkleColor::Amethyst, SparkleColor::Scarlet],
            fade: true,
            animate_fade: true,
            directional: true,
            direction: 90,
            duration: 2.0,
            contours: true,
            animate_lines: true,
            cursor_react: true,
            tint_alpha: 0.62,
        };
        let p = look.palette(None, 0.62).expect("sparkle palette");
        let glass = Glass::new(&gfx, (1920.0, 1080.0))?;
        let style = GlassStyle::new(&gfx, Backdrop::Solid, 1.0, 1.0)?.liquid(true).sparkle(Some(look));
        glass.style(&style, &p)?;
        glass.show()?;
        glass.move_to(Shape { rect: rect(20.0, 20.0, 420.0, 260.0), radius: 18.0 }, None)?;
        glass.sparkle_pointer(Some((180.0, 110.0)));
        glass.sparkle_click((180.0, 110.0), Instant::now());
        let next = glass.tick(Instant::now())?;
        assert!(next.is_some(), "animated sparkle glass schedules a wakeup");
        // Switching back to plain glass disposes the SparkleSurface cleanly.
        glass.style(&style.sparkle(None), &p)?;
        assert!(glass.sparkle.borrow().is_none());
        Ok(())
    }
}
