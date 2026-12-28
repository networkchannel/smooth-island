//! Exact Direct2D renderer for Sparkle themes: 118° linear + dual radial glow blobs,
//! static multi-stop gradients, animated uniform & directional cosine-eased fades,
//! animated topographic contour lines, radial cursor halo, pointer distortion, and click ripples.
use crate::gfx::{Gfx, Layer};
use crate::painter::Painter;
use smooth_shapes::color::Color;
use smooth_shapes::sparkle::{ClickRing, ContourMesh, CycleState, PointerState, SparkleColor, SparkleLook, SparkleTokens};
use smooth_shapes::Rect;
use std::mem::ManuallyDrop;
use std::rc::Rc;
use std::sync::OnceLock;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Graphics::Direct2D::Common::*;
use windows::Win32::Graphics::Direct2D::*;
use windows_numerics::{Matrix3x2, Vector2};

static EPOCH: OnceLock<Instant> = OnceLock::new();

/// Process-wide shared animation epoch so every bar island, Dynamic Island, and panel stays in phase.
pub fn sparkle_epoch() -> Instant {
    *EPOCH.get_or_init(Instant::now)
}

pub fn sparkle_elapsed(now: Instant) -> f32 {
    now.saturating_duration_since(sparkle_epoch()).as_secs_f32()
}

fn d2d_color(v: Color) -> D2D1_COLOR_F {
    D2D1_COLOR_F { r: v.r, g: v.g, b: v.b, a: v.a }
}

fn d2d_rect(v: Rect) -> D2D_RECT_F {
    D2D_RECT_F { left: v.x, top: v.y, right: v.right(), bottom: v.bottom() }
}

fn v2(x: f32, y: f32) -> Vector2 {
    Vector2 { X: x, Y: y }
}

fn infinite_rect() -> D2D_RECT_F {
    D2D_RECT_F { left: -1e7, top: -1e7, right: 1e7, bottom: 1e7 }
}

fn identity_matrix() -> Matrix3x2 {
    Matrix3x2 { M11: 1.0, M12: 0.0, M21: 0.0, M22: 1.0, M31: 0.0, M32: 0.0 }
}

fn linear_brush(dc: &ID2D1DeviceContext, stops: &[(f32, Color)], a: (f32, f32), b: (f32, f32)) -> Option<ID2D1LinearGradientBrush> {
    unsafe {
        let s: Vec<_> = stops.iter().map(|&(pos, col)| D2D1_GRADIENT_STOP { position: pos, color: d2d_color(col) }).collect();
        let col = dc.cast::<ID2D1RenderTarget>().ok()?.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
        dc.CreateLinearGradientBrush(&D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES { startPoint: v2(a.0, a.1), endPoint: v2(b.0, b.1) }, None, &col).ok()
    }
}

fn radial_brush(dc: &ID2D1DeviceContext, stops: &[(f32, Color)], cx: f32, cy: f32, rx: f32, ry: f32) -> Option<ID2D1RadialGradientBrush> {
    if rx <= 0.0 || ry <= 0.0 {
        return None;
    }
    unsafe {
        let s: Vec<_> = stops.iter().map(|&(pos, col)| D2D1_GRADIENT_STOP { position: pos, color: d2d_color(col) }).collect();
        let col = dc.cast::<ID2D1RenderTarget>().ok()?.CreateGradientStopCollection(&s, D2D1_GAMMA_2_2, D2D1_EXTEND_MODE_CLAMP).ok()?;
        dc.CreateRadialGradientBrush(&D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES { center: v2(cx, cy), gradientOriginOffset: v2(0.0, 0.0), radiusX: rx, radiusY: ry }, None, &col).ok()
    }
}

/// Endpoints of a CSS `linear-gradient(<deg>deg)` across a `(w, h)` box.
fn angle_line(w: f32, h: f32, deg: f32) -> ((f32, f32), (f32, f32)) {
    let rad = deg.to_radians();
    let (dx, dy) = (rad.sin(), -rad.cos());
    let half = (dx.abs() * w + dy.abs() * h) * 0.5;
    ((w * 0.5 - dx * half, h * 0.5 - dy * half), (w * 0.5 + dx * half, h * 0.5 + dy * half))
}

fn mix_rgba(a: Color, b: Color, t: f32) -> Color {
    Color { r: a.r + (b.r - a.r) * t, g: a.g + (b.g - a.g) * t, b: a.b + (b.b - a.b) * t, a: a.a + (b.a - a.a) * t }
}

fn mix_tokens(a: SparkleTokens, b: SparkleTokens, t: f32) -> SparkleTokens {
    SparkleTokens {
        swatch: mix_rgba(a.swatch, b.swatch, t),
        radial1: mix_rgba(a.radial1, b.radial1, t),
        radial2: mix_rgba(a.radial2, b.radial2, t),
        grad_c: mix_rgba(a.grad_c, b.grad_c, t),
        grad_d: mix_rgba(a.grad_d, b.grad_d, t),
        grad_e: mix_rgba(a.grad_e, b.grad_e, t),
        panel: mix_rgba(a.panel, b.panel, t),
        solid: mix_rgba(a.solid, b.solid, t),
        text: mix_rgba(a.text, b.text, t),
        accent: mix_rgba(a.accent, b.accent, t),
        line: mix_rgba(a.line, b.line, t),
        contour: mix_rgba(a.contour, b.contour, t),
        halo: mix_rgba(a.halo, b.halo, t),
    }
}

fn capsule_darken(c: Color) -> Color {
    c.mix(Color::BLACK, 0.54).alpha(1.0)
}

/// Paint one Sparkle palette background (`118deg` linear + dual radial glow ellipses) at full opacity `1.0`.
fn paint_single_bg(dc: &ID2D1DeviceContext, w: f32, h: f32, tok: SparkleTokens, capsule: bool) {
    let box_rect = D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h };
    let (gc, gd, ge) =
        if capsule { (capsule_darken(tok.grad_c), capsule_darken(tok.grad_d), capsule_darken(tok.grad_e)) } else { (tok.grad_c.alpha(1.0), tok.grad_d.alpha(1.0), tok.grad_e.alpha(1.0)) };
    let (p0, p1) = angle_line(w, h, 118.0);
    if let Some(br) = linear_brush(dc, &[(0.04, gc), (0.56, gd), (1.0, ge)], p0, p1) {
        unsafe { dc.FillRectangle(&box_rect, &br) };
    }
    let radial_k = if capsule { 0.34 } else { 1.0 };
    if tok.radial2.a > 0.002 {
        let c2 = tok.radial2.alpha(tok.radial2.a * radial_k);
        if let Some(br) = radial_brush(dc, &[(0.0, c2), (0.80, c2.alpha(0.0))], 0.10 * w, -0.19 * h, 0.50 * w, 1.30 * h) {
            unsafe { dc.FillRectangle(&box_rect, &br) };
        }
    }
    if tok.radial1.a > 0.002 {
        let c1 = tok.radial1.alpha(tok.radial1.a * radial_k);
        if let Some(br) = radial_brush(dc, &[(0.0, c1), (0.83, c1.alpha(0.0))], 0.63 * w, 1.13 * h, 0.52 * w, 1.18 * h) {
            unsafe { dc.FillRectangle(&box_rect, &br) };
        }
    }
}

/// Paint Sparkle's static multi-colour directional gradient (`!animate_fade`).
fn paint_fixed_bg(dc: &ID2D1DeviceContext, w: f32, h: f32, look: &SparkleLook, capsule: bool) {
    let box_rect = D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h };
    let n = look.colors.len().max(1);
    let mut stops = Vec::with_capacity(n);
    for (i, &col) in look.colors.iter().enumerate() {
        let pos = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
        let d = col.tokens().grad_d;
        stops.push((pos, if capsule { capsule_darken(d) } else { d.alpha(1.0) }));
    }
    let (p0, p1) = angle_line(w, h, look.direction as f32);
    if let Some(br) = linear_brush(dc, &stops, p0, p1) {
        unsafe { dc.FillRectangle(&box_rect, &br) };
    }
    let radial_k = if capsule { 0.34 } else { 1.0 };
    for (i, &col) in look.colors.iter().enumerate() {
        let tok = col.tokens();
        let rad = if tok.radial1.a > 0.002 { tok.radial1 } else { tok.radial2 };
        if rad.a <= 0.002 {
            continue;
        }
        let c = rad.alpha(rad.a * radial_k);
        let (cx, cy) = if i % 2 == 0 { (0.18 * w, 0.12 * h) } else { (0.84 * w, 0.88 * h) };
        if let Some(br) = radial_brush(dc, &[(0.0, c), (0.78, c.alpha(0.0))], cx, cy, 0.62 * w, 0.95 * h) {
            unsafe { dc.FillRectangle(&box_rect, &br) };
        }
    }
}

fn push_layer_with(dc: &ID2D1DeviceContext, mask: Option<ID2D1Geometry>, opacity: f32, opacity_brush: Option<ID2D1Brush>) {
    let params = D2D1_LAYER_PARAMETERS1 {
        contentBounds: infinite_rect(),
        geometricMask: ManuallyDrop::new(mask),
        maskAntialiasMode: D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
        maskTransform: identity_matrix(),
        opacity,
        opacityBrush: ManuallyDrop::new(opacity_brush),
        layerOptions: D2D1_LAYER_OPTIONS1_NONE,
    };
    unsafe {
        dc.PushLayer(&params, None);
        // Release the owned COM refs placed inside ManuallyDrop once Direct2D has copied them.
        let mut p = params;
        ManuallyDrop::drop(&mut p.geometricMask);
        ManuallyDrop::drop(&mut p.opacityBrush);
    }
}

/// Paint the complete Sparkle background + cursor halo + topographic contour lines in local `(0..w, 0..h)` coordinates.
/// If `radius > 0.0`, everything is clipped to a rounded rectangle of `area` (used by offscreen `--render`).
#[allow(clippy::too_many_arguments)]
pub fn paint_sparkle(
    p: &Painter,
    area: Rect,
    radius: f32,
    look: &SparkleLook,
    capsule: bool,
    tone: Option<Color>,
    elapsed: f32,
    mesh: &ContourMesh,
    pointer: Option<&PointerState>,
    rings: &[ClickRing],
    scratch: &mut Vec<(f32, f32, bool)>,
) {
    if !look.active() || area.w <= 0.0 || area.h <= 0.0 {
        return;
    }
    let dc = p.dc();
    let factory = &p.gfx().factory;
    let (w, h) = (area.w, area.h);
    let cycle = look.cycle(elapsed);

    // Optional rounded-rectangle clip (for offscreen preview rendering; live Glass clips in compositor).
    let clipped = if radius > 0.0 {
        let q = radius.min(w * 0.5).min(h * 0.5);
        unsafe { factory.CreateRoundedRectangleGeometry(&D2D1_ROUNDED_RECT { rect: d2d_rect(area), radiusX: q, radiusY: q }).ok() }
            .and_then(|g| g.cast::<ID2D1Geometry>().ok())
            .map(|geo| {
                push_layer_with(dc, Some(geo), 1.0, None);
            })
            .is_some()
    } else {
        false
    };

    // 1. Background layer (with uniform glass opacity so radial/wipe layers never thicken alpha).
    let base_alpha = if capsule { 1.0 } else { (look.tint_alpha + 0.14).clamp(0.42, 0.95) };
    let wrapped_alpha = base_alpha < 0.999;
    if wrapped_alpha {
        push_layer_with(dc, None, base_alpha, None);
    }

    if let Some(t) = tone.filter(|_| capsule) {
        let box_rect = D2D_RECT_F { left: 0.0, top: 0.0, right: w, bottom: h };
        let stops = [(0.0, t.mix(Color::WHITE, 0.035)), (0.36, t), (1.0, t.mix(Color::BLACK, 0.12))];
        if let Some(br) = linear_brush(dc, &stops, (0.0, 0.0), (0.0, h)) {
            unsafe { dc.FillRectangle(&box_rect, &br) };
        }
    } else if cycle.fixed {
        paint_fixed_bg(dc, w, h, look, capsule);
    } else if look.animating_fade() && !cycle.holding {
        if !look.directional {
            let tok = mix_tokens(cycle.from.tokens(), cycle.to.tokens(), cycle.u);
            paint_single_bg(dc, w, h, tok, capsule);
        } else if cycle.u <= 0.001 {
            paint_single_bg(dc, w, h, cycle.from.tokens(), capsule);
        } else if cycle.u >= 0.999 {
            paint_single_bg(dc, w, h, cycle.to.tokens(), capsule);
        } else {
            paint_single_bg(dc, w, h, cycle.from.tokens(), capsule);
            let (dx, dy) = look.axis();
            let span = (dx.abs() * w + dy.abs() * h).max(1.0);
            let (front, back) = cycle.wipe();
            let tail = (back - 0.5) * span;
            let edge = (front - 0.5) * span;
            let a = (w * 0.5 + dx * tail, h * 0.5 + dy * tail);
            let b = (w * 0.5 + dx * edge, h * 0.5 + dy * edge);
            if let Some(mask) = linear_brush(dc, &[(0.0, Color::WHITE.alpha(1.0)), (1.0, Color::WHITE.alpha(0.0))], a, b) {
                if let Ok(mask_br) = mask.cast::<ID2D1Brush>() {
                    push_layer_with(dc, None, 1.0, Some(mask_br));
                    paint_single_bg(dc, w, h, cycle.to.tokens(), capsule);
                    unsafe { dc.PopLayer() };
                }
            }
        }
    } else {
        paint_single_bg(dc, w, h, cycle.from.tokens(), capsule);
    }

    if wrapped_alpha {
        unsafe { dc.PopLayer() };
    }

    // 2. Cursor radial halo.
    let active_ptr = pointer.filter(|ptr| look.cursor_react && ptr.active());
    let halo_r = mesh.radius();
    if let Some(ptr) = active_ptr {
        let halo = look.halo_color();
        let a = if capsule { 0.14 * ptr.amount } else { 0.18 * ptr.amount };
        if let Some(br) = radial_brush(dc, &[(0.0, halo.alpha(a)), (1.0, halo.alpha(0.0))], ptr.x, ptr.y, halo_r, halo_r) {
            unsafe {
                dc.FillEllipse(&D2D1_ELLIPSE { point: v2(ptr.x, ptr.y), radiusX: halo_r, radiusY: halo_r }, &br);
            }
        }
    }

    // 3. Topographic contour lines.
    if look.contours && !mesh.points.is_empty() {
        mesh.evaluate(elapsed, look.animate_lines, active_ptr, rings, scratch);
        if let Some(path) = build_contour_path(factory, scratch) {
            let stroke_w = if mesh.compact { 1.0 } else { 0.9 };
            let base_a = if capsule { 0.135 } else { 0.148 };
            let stroke_style = p.round_stroke();
            // On a panel the lines belong to its edges: in the middle there is something to read.
            let quiet = (!mesh.compact && !capsule)
                .then(|| {
                    let stops = [(0.0, Color::WHITE.alpha(0.16)), (0.55, Color::WHITE.alpha(0.24)), (0.85, Color::WHITE.alpha(0.62)), (1.0, Color::WHITE.alpha(1.0))];
                    radial_brush(dc, &stops, w * 0.5, h * 0.5, w * 0.72, h * 0.72)
                })
                .flatten()
                .and_then(|b| b.cast::<ID2D1Brush>().ok());
            let layered = quiet.is_some();
            if layered {
                push_layer_with(dc, None, 1.0, quiet);
            }
            let multi_grad = cycle.fixed || (look.animating_fade() && look.directional && !cycle.holding);
            if multi_grad {
                if let Some(br) = contour_gradient_brush(dc, w, h, look, &cycle, base_a) {
                    unsafe { dc.DrawGeometry(&path, &br, stroke_w, stroke_style) };
                }
                if let Some(ptr) = active_ptr {
                    if let Some(br) = contour_gradient_brush(dc, w, h, look, &cycle, 0.34 * ptr.amount) {
                        if let Some(geo) =
                            unsafe { factory.CreateEllipseGeometry(&D2D1_ELLIPSE { point: v2(ptr.x, ptr.y), radiusX: halo_r, radiusY: halo_r }).ok() }.and_then(|g| g.cast::<ID2D1Geometry>().ok())
                        {
                            push_layer_with(dc, Some(geo), 1.0, None);
                            unsafe {
                                dc.DrawGeometry(&path, &br, stroke_w, stroke_style);
                                dc.PopLayer();
                            }
                        }
                    }
                }
            } else {
                let col = if look.animating_fade() && !look.directional { mix_rgba(cycle.from.tokens().contour, cycle.to.tokens().contour, cycle.u) } else { cycle.from.tokens().contour };
                if let Some(ptr) = active_ptr {
                    let stops = [(0.0, col.alpha((base_a + 0.49 * ptr.amount).min(1.0))), (0.42, col.alpha((base_a + 0.23 * ptr.amount).min(1.0))), (1.0, col.alpha(base_a))];
                    if let Some(br) = radial_brush(dc, &stops, ptr.x, ptr.y, halo_r, halo_r) {
                        unsafe { dc.DrawGeometry(&path, &br, stroke_w, stroke_style) };
                    }
                } else if let Some(br) = unsafe { dc.CreateSolidColorBrush(&d2d_color(col.alpha(base_a)), None).ok() } {
                    unsafe { dc.DrawGeometry(&path, &br, stroke_w, stroke_style) };
                }
            }
            if layered {
                unsafe { dc.PopLayer() };
            }
        }
    }

    if clipped {
        unsafe { dc.PopLayer() };
    }
}

fn contour_gradient_brush(dc: &ID2D1DeviceContext, w: f32, h: f32, look: &SparkleLook, cycle: &CycleState, alpha: f32) -> Option<ID2D1LinearGradientBrush> {
    if cycle.fixed {
        let n = look.colors.len().max(1);
        let stops: Vec<_> = look
            .colors
            .iter()
            .enumerate()
            .map(|(i, &col)| {
                let pos = if n == 1 { 0.0 } else { i as f32 / (n - 1) as f32 };
                (pos, col.tokens().contour.alpha(alpha))
            })
            .collect();
        let (p0, p1) = angle_line(w, h, look.direction as f32);
        linear_brush(dc, &stops, p0, p1)
    } else {
        let (dx, dy) = look.axis();
        let span = (dx.abs() * w + dy.abs() * h).max(1.0);
        let (front, back) = cycle.wipe();
        let tail = (back - 0.5) * span;
        let edge = (front - 0.5) * span;
        let a = (w * 0.5 + dx * tail, h * 0.5 + dy * tail);
        let b = (w * 0.5 + dx * edge, h * 0.5 + dy * edge);
        let stops = [(0.0, cycle.to.tokens().contour.alpha(alpha)), (1.0, cycle.from.tokens().contour.alpha(alpha))];
        linear_brush(dc, &stops, a, b)
    }
}

fn build_contour_path(factory: &ID2D1Factory1, pts: &[(f32, f32, bool)]) -> Option<ID2D1PathGeometry1> {
    unsafe {
        let g = factory.CreatePathGeometry().ok()?;
        let s = g.Open().ok()?;
        let mut open = false;
        for &(x, y, start) in pts {
            if start {
                if open {
                    s.EndFigure(D2D1_FIGURE_END_OPEN);
                }
                s.BeginFigure(v2(x, y), D2D1_FIGURE_BEGIN_HOLLOW);
                open = true;
            } else if open {
                s.AddLine(v2(x, y));
            }
        }
        if open {
            s.EndFigure(D2D1_FIGURE_END_OPEN);
        }
        s.Close().ok()?;
        Some(g)
    }
}

/// Live animated Sparkle layer owned by a `Glass` piece when a Sparkle theme is active.
pub struct SparkleSurface {
    pub layer: Layer,
    mesh: ContourMesh,
    pointer: PointerState,
    rings: Vec<ClickRing>,
    scratch: Vec<(f32, f32, bool)>,
    last_paint: Option<Instant>,
    last_size: (u32, u32),
    last_pair: Option<(SparkleColor, SparkleColor)>,
    compact: bool,
    dirty: bool,
}

impl SparkleSurface {
    pub fn new(gfx: &Rc<Gfx>) -> Result<Self> {
        let layer = gfx.lively_layer()?;
        layer.stretch()?;
        Ok(Self {
            layer,
            mesh: ContourMesh::default(),
            pointer: PointerState::default(),
            rings: Vec::with_capacity(3),
            scratch: Vec::new(),
            last_paint: None,
            last_size: (0, 0),
            last_pair: None,
            compact: false,
            dirty: true,
        })
    }

    pub fn mark_dirty(&mut self) {
        self.dirty = true;
    }

    pub fn pointer(&mut self, local: Option<(f32, f32)>) -> bool {
        match local {
            Some((x, y)) => {
                self.pointer.follow(x, y);
                self.dirty = true;
                true
            }
            None if self.pointer.inside => {
                self.pointer.leave();
                self.dirty = true;
                true
            }
            None => false,
        }
    }

    pub fn click(&mut self, local: (f32, f32), now: Instant) {
        self.pointer.follow(local.0, local.1);
        if self.rings.len() >= 3 {
            self.rings.remove(0);
        }
        self.rings.push(ClickRing { x: local.0, y: local.1, at: sparkle_elapsed(now) });
        self.dirty = true;
    }

    /// Paint the surface if needed and return `(next_wakeup, cycle, painted)` (`None` when completely static).
    #[allow(clippy::too_many_arguments)]
    pub fn step(&mut self, look: &SparkleLook, capsule: bool, tone: Option<Color>, logical_size: (f32, f32), scale: f32, now: Instant, force: bool) -> Result<(Option<Instant>, CycleState, bool)> {
        let elapsed = sparkle_elapsed(now);
        let cycle = look.cycle(elapsed);
        let (w, h) = (logical_size.0, logical_size.1);
        if w < 2.0 || h < 2.0 {
            self.dirty = true;
            return Ok((None, cycle, false));
        }

        self.rings.retain(|r| elapsed - r.at <= 1.35);
        if !look.cursor_react {
            self.pointer = PointerState::default();
            self.rings.clear();
        }

        let compact = h < 84.0 || capsule;
        let fading_now = look.animating_fade() && !cycle.holding;
        let fading_hold = look.animating_fade() && cycle.holding;
        let lines_moving = look.animating_lines();
        let ptr_moving = look.cursor_react && self.pointer.moving();
        let has_rings = look.cursor_react && !self.rings.is_empty();
        let active_anim = fading_now || lines_moving || ptr_moving || has_rings;

        let interval = if ptr_moving || has_rings {
            Duration::from_millis(24)
        } else if compact {
            Duration::from_millis(66)
        } else {
            Duration::from_millis(33)
        };

        let key = (w.round() as u32, h.round() as u32);
        let size_changed = key != self.last_size || compact != self.compact;
        let pair_changed = self.last_pair != Some((cycle.from, cycle.to));
        let due = self.last_paint.is_none_or(|t| now.saturating_duration_since(t) >= interval);
        let need_paint = force || self.dirty || self.layer.stale() || size_changed || pair_changed || (active_anim && due);

        if need_paint {
            if look.contours && (size_changed || self.mesh.points.is_empty()) {
                self.mesh = ContourMesh::build(w, h, compact);
            }
            if look.cursor_react {
                let dt = self.last_paint.map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f32());
                self.pointer.advance(dt);
            }
            let render_scale = if compact { scale.min(1.25) } else { scale.min(1.0) };
            let ptr = look.cursor_react.then_some(&self.pointer);
            let rings = &self.rings;
            let mesh = &self.mesh;
            let scratch = &mut self.scratch;
            self.layer.paint(w, h, render_scale, |p| {
                paint_sparkle(p, p.area(), 0.0, look, capsule, tone, elapsed, mesh, ptr, rings, scratch);
            })?;
            self.last_paint = Some(now);
            self.last_size = key;
            self.last_pair = Some((cycle.from, cycle.to));
            self.compact = compact;
            self.dirty = false;
        }

        // Re-check moving after advancing pointer so settling stops waking the loop immediately.
        let still_anim = fading_now || lines_moving || (look.cursor_react && (self.pointer.moving() || !self.rings.is_empty()));
        let next = if still_anim {
            Some(self.last_paint.unwrap_or(now) + interval)
        } else if fading_hold {
            cycle.wake_in.map(|secs| now + Duration::from_secs_f32(secs))
        } else {
            None
        };
        Ok((next, cycle, need_paint))
    }
}
