//! Exact Sparkle theme specification: palettes, radial/linear gradients, cycle clock,
//! and animated topographic contour geometry with cursor distortion and click ripples.
use crate::color::{rgb, Color, Palette};
use std::f32::consts::{PI, TAU};

/// One of the four Sparkle colour families, in exact correspondence with SparkleClient.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum SparkleColor {
    Obsidian,
    Lapis,
    Amethyst,
    Scarlet,
}

impl SparkleColor {
    pub const ALL: &'static [SparkleColor] = &[SparkleColor::Obsidian, SparkleColor::Lapis, SparkleColor::Amethyst, SparkleColor::Scarlet];

    pub fn tokens(self) -> SparkleTokens {
        match self {
            SparkleColor::Obsidian => SparkleTokens {
                swatch: rgb(0x9899a6),
                radial1: Color::BLACK.alpha(0.0),
                radial2: Color::BLACK.alpha(0.0),
                grad_c: rgb(0x101010),
                grad_d: rgb(0x101010),
                grad_e: rgb(0x101010),
                panel: rgb(0x151515),
                solid: rgb(0x151515),
                text: rgb(0xf3f3f3),
                accent: rgb(0xd0d0da),
                line: rgb(0x9899a6),
                contour: rgb(0xffffff),
                halo: rgb(0xffffff),
            },
            SparkleColor::Lapis => SparkleTokens {
                swatch: rgb(0x508eff),
                radial1: rgb(0x1559e5).alpha(0xe0 as f32 / 255.0),
                radial2: rgb(0x1244b6).alpha(0xdc as f32 / 255.0),
                grad_c: rgb(0x05153e),
                grad_d: rgb(0x092870),
                grad_e: rgb(0x040d2b),
                panel: rgb(0x041333),
                solid: rgb(0x061945),
                text: rgb(0xdcecff),
                accent: rgb(0x508eff),
                line: rgb(0x80baff),
                contour: rgb(0x7bb8ff),
                halo: rgb(0x5da4ff),
            },
            SparkleColor::Amethyst => SparkleTokens {
                swatch: rgb(0x9981ff),
                radial1: rgb(0x7138da).alpha(0xaa as f32 / 255.0),
                radial2: rgb(0x4643c4).alpha(0xaa as f32 / 255.0),
                grad_c: rgb(0x11113b),
                grad_d: rgb(0x1e1149),
                grad_e: rgb(0x130f32),
                panel: rgb(0x100d2b),
                solid: rgb(0x190d45),
                text: rgb(0xe8e0ff),
                accent: rgb(0xad96ff),
                line: rgb(0xb4adff),
                contour: rgb(0xc1a6ff),
                halo: rgb(0xc0a0ff),
            },
            SparkleColor::Scarlet => SparkleTokens {
                swatch: rgb(0xff6255),
                radial1: rgb(0xe42112).alpha(0xaa as f32 / 255.0),
                radial2: rgb(0xbe2112).alpha(0xaa as f32 / 255.0),
                grad_c: rgb(0x270909),
                grad_d: rgb(0x430909),
                grad_e: rgb(0x1b090b),
                panel: rgb(0x210708),
                solid: rgb(0x2d0b0c),
                text: rgb(0xffe4da),
                accent: rgb(0xff6951),
                line: rgb(0xff8067),
                contour: rgb(0xff9479),
                halo: rgb(0xff7352),
            },
        }
    }
}

/// Complete colour token set for one Sparkle palette.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SparkleTokens {
    pub swatch: Color,
    pub radial1: Color,
    pub radial2: Color,
    pub grad_c: Color,
    pub grad_d: Color,
    pub grad_e: Color,
    pub panel: Color,
    pub solid: Color,
    pub text: Color,
    pub accent: Color,
    pub line: Color,
    pub contour: Color,
    pub halo: Color,
}

/// Runtime Sparkle visual configuration passed from `Look` to `Glass` and the preview renderer.
#[derive(Clone, Debug, PartialEq)]
pub struct SparkleLook {
    /// 1..=4 selected Sparkle colours (empty means Sparkle is inactive).
    pub colors: Vec<SparkleColor>,
    /// Multi-colour fade/gradient enabled (only takes effect when `colors.len() > 1`).
    pub fade: bool,
    /// Animate fade cycle (`true`) or hold a static multi-stop directional gradient (`false`).
    pub animate_fade: bool,
    /// Directional wave wipe (`true`) or uniform crossfade (`false`) when animating fades.
    pub directional: bool,
    /// Angle in degrees (`0..=315` in `45°` steps; `0` = Up, `90` = Right).
    pub direction: u16,
    /// Transition duration in seconds (`0.5..=6.0` in `0.5` steps), excluding the 1s hold phase.
    pub duration: f32,
    /// Draw Sparkle's topographic contour lines on surfaces.
    pub contours: bool,
    /// Continuously animate the contour waves.
    pub animate_lines: bool,
    /// React to pointer proximity (push + radial halo) and clicks (expanding ripples).
    pub cursor_react: bool,
    /// Surface tint opacity multiplier (derived from Smooth's tint slider & glass style).
    pub tint_alpha: f32,
}

impl SparkleLook {
    pub fn active(&self) -> bool {
        !self.colors.is_empty()
    }
    pub fn fading(&self) -> bool {
        self.fade && self.colors.len() > 1
    }
    pub fn animating_fade(&self) -> bool {
        self.fading() && self.animate_fade
    }
    pub fn animating_lines(&self) -> bool {
        self.contours && self.animate_lines
    }
    /// Direction unit vector matching CSS `linear-gradient(<deg>deg)`:
    /// `0°` = up `(0, -1)`, `90°` = right `(1, 0)`, `180°` = down `(0, 1)`, `270°` = left `(-1, 0)`.
    pub fn axis(&self) -> (f32, f32) {
        let rad = (self.direction as f32).to_radians();
        (rad.sin(), -rad.cos())
    }
    /// Cursor halo RGB: neutral soft lavender-white (`210, 220, 255`) while any fade is active,
    /// or the primary palette's dedicated halo colour otherwise (exact `autoquest.js` behaviour).
    pub fn halo_color(&self) -> Color {
        if self.fading() {
            rgb(0xd2dcff)
        } else {
            self.colors.first().copied().unwrap_or(SparkleColor::Obsidian).tokens().halo
        }
    }
    /// Compute the cycle state at `elapsed_secs` matching Sparkle's 1s hold + cosine transition.
    pub fn cycle(&self, elapsed_secs: f32) -> CycleState {
        let n = self.colors.len();
        if n == 0 {
            return CycleState::single(SparkleColor::Obsidian);
        }
        if !self.fading() {
            return CycleState::single(self.colors[0]);
        }
        if !self.animate_fade {
            return CycleState { from: self.colors[0], to: *self.colors.last().unwrap(), u: 0.0, holding: true, wake_in: None, fixed: true };
        }
        let dur = self.duration.clamp(0.5, 6.0);
        let period = dur + 1.0;
        let t = elapsed_secs.max(0.0);
        let cycle = (t / period).floor() as usize;
        let phase = t - (cycle as f32) * period;
        let from = self.colors[cycle % n];
        let to = self.colors[(cycle + 1) % n];
        if phase < 1.0 {
            CycleState { from, to, u: 0.0, holding: true, wake_in: Some((1.0 - phase).max(0.016)), fixed: false }
        } else {
            let progress = ((phase - 1.0) / dur).clamp(0.0, 1.0);
            let u = (1.0 - (PI * progress).cos()) * 0.5;
            CycleState { from, to, u, holding: false, wake_in: None, fixed: false }
        }
    }
    /// Build Smooth's `Palette` for the chosen Sparkle colours (used for text, cards, buttons, accents, rim).
    pub fn palette(&self, accent_override: Option<Color>, strength: f32) -> Option<Palette> {
        if self.colors.is_empty() {
            return None;
        }
        let first = self.colors[0].tokens();
        if !self.fading() {
            return Some(Palette::sparkle(first.grad_d, first.grad_e, first.solid, first.text, accent_override.unwrap_or(first.accent), first.line, strength));
        }
        let last = self.colors.last().unwrap().tokens();
        let avg = |pick: fn(SparkleTokens) -> Color| -> Color {
            let mut acc = pick(first);
            for (i, &col) in self.colors.iter().enumerate().skip(1) {
                acc = acc.mix(pick(col.tokens()), 1.0 / (i + 1) as f32);
            }
            acc
        };
        Some(Palette::sparkle(first.grad_d, last.grad_d.mix(last.grad_e, 0.42), avg(|t| t.solid), avg(|t| t.text), accent_override.unwrap_or_else(|| avg(|t| t.accent)), avg(|t| t.line), strength))
    }
}

/// Snapshot of Sparkle's fade clock at a point in time.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CycleState {
    pub from: SparkleColor,
    pub to: SparkleColor,
    /// Cosine-eased interpolation progress in `0.0..=1.0`.
    pub u: f32,
    /// True during the 1-second hold phase before each fade transition.
    pub holding: bool,
    /// Seconds until the hold phase ends (if holding during an animated fade).
    pub wake_in: Option<f32>,
    /// True for static multi-stop directional gradient (`fade && !animate_fade`).
    pub fixed: bool,
}

impl CycleState {
    fn single(c: SparkleColor) -> Self {
        Self { from: c, to: c, u: 0.0, holding: true, wake_in: None, fixed: false }
    }
    /// Directional wipe wave front and tail fractions (`front = 1.55 * u`, `back = front - 0.55`).
    pub fn wipe(&self) -> (f32, f32) {
        let front = 1.55 * self.u;
        (front, front - 0.55)
    }
}

/// Pointer tracking state for cursor contour distortion & halo (exact `autoquest.js` easing).
#[derive(Clone, Copy, Debug, Default)]
pub struct PointerState {
    pub x: f32,
    pub y: f32,
    pub tx: f32,
    pub ty: f32,
    pub amount: f32,
    pub inside: bool,
}

impl PointerState {
    pub fn follow(&mut self, x: f32, y: f32) {
        self.tx = x;
        self.ty = y;
        if self.amount < 0.01 {
            self.x = x;
            self.y = y;
        }
        self.inside = true;
    }
    pub fn leave(&mut self) {
        self.inside = false;
    }
    pub fn advance(&mut self, dt: f32) {
        let dt = dt.clamp(0.0, 0.06);
        let ease = 1.0 - (-dt * 11.0).exp();
        self.x += (self.tx - self.x) * ease;
        self.y += (self.ty - self.y) * ease;
        let target = if self.inside { 1.0 } else { 0.0 };
        self.amount += (target - self.amount) * (1.0 - (-dt * 7.0).exp());
        if !self.inside && self.amount < 0.0015 {
            self.amount = 0.0;
        }
    }
    pub fn moving(&self) -> bool {
        if self.inside {
            self.amount < 0.995 || (self.tx - self.x).abs() + (self.ty - self.y).abs() > 0.15
        } else {
            self.amount > 0.002
        }
    }
    pub fn active(&self) -> bool {
        self.amount > 0.002
    }
}

/// Expanding click ripple ring (`1.35s` lifetime, `335 px/s` speed, exact `autoquest.js`).
#[derive(Clone, Copy, Debug)]
pub struct ClickRing {
    pub x: f32,
    pub y: f32,
    pub at: f32,
}

/// Precomputed trig terms for one vertex on a Sparkle contour loop.
#[derive(Clone, Copy, Debug)]
pub struct ContourPoint {
    pub px: f32,
    pub py: f32,
    pub sin_v07: f32,
    pub cos_v07: f32,
    pub cos_s: f32,
    pub sin_s: f32,
    pub cos_s08: f32,
    pub sin_s08: f32,
    pub sin_v: f32,
    pub cos_v: f32,
    pub sin_py018: f32,
    pub cos_py018: f32,
    pub sin_px016: f32,
    pub cos_px016: f32,
    pub start: bool,
}

/// Four eccentric multi-harmonic organic centres from `SparkleClient/src/renderer/autoquest.js`.
const CENTRES: [(f32, f32, f32, f32, f32); 4] = [(-0.04, 0.08, 0.56, 0.63, 1.0), (1.04, 0.97, 0.65, 0.66, 3.8), (0.97, -0.21, 0.38, 0.49, 2.0), (0.07, 1.15, 0.42, 0.48, 5.0)];

/// Precomputed Sparkle topographic contour mesh for a `(w, h)` surface.
#[derive(Clone, Debug, Default)]
pub struct ContourMesh {
    pub w: f32,
    pub h: f32,
    pub compact: bool,
    pub points: Vec<ContourPoint>,
}

impl ContourMesh {
    /// Build or rebuild the contour geometry for a surface of logical size `(w, h)`.
    pub fn build(w: f32, h: f32, compact: bool) -> Self {
        if w < 2.0 || h < 2.0 {
            return Self { w, h, compact, points: vec![] };
        }
        let levels: usize = if compact { 11 } else { 28 };
        let step = if compact { 8.0 } else { (w.hypot(h) * 0.0115).clamp(11.0, 18.0) };
        let extra = if compact { 20usize } else { 28usize };
        let mut points = Vec::with_capacity(if compact { 512 } else { 1800 });
        for &(cx, cy, a, b, phase) in &CENTRES {
            for i in 1..=levels {
                let u = i as f32 / levels as f32;
                let n = ((TAU * (a * w).max(b * h) * u / step).ceil() as usize) + extra;
                let mut start = true;
                for j in 0..=n {
                    let t = j as f32 * TAU / n as f32;
                    let m = u * (1.0 + 0.085 * (3.0 * t + phase + u * 2.0).sin() + 0.08 * (5.0 * t - phase + u).sin() + 0.035 * (8.0 * t + phase - u * 3.0).cos());
                    let px = w * (cx + a * m * t.cos());
                    let py = h * (cy + b * m * t.sin());
                    if px < -110.0 || px > w + 110.0 || py < -110.0 || py > h + 110.0 {
                        start = true;
                        continue;
                    }
                    let s = px * 0.009 + py * 0.005;
                    let v = py * 0.013 - px * 0.003;
                    let (sin_v07, cos_v07) = (v * 0.7).sin_cos();
                    let (sin_s, cos_s) = s.sin_cos();
                    let (sin_s08, cos_s08) = (s * 0.8).sin_cos();
                    let (sin_v, cos_v) = v.sin_cos();
                    let (sin_py018, cos_py018) = (py * 0.018).sin_cos();
                    let (sin_px016, cos_px016) = (px * 0.016).sin_cos();
                    points.push(ContourPoint { px, py, sin_v07, cos_v07, cos_s, sin_s, cos_s08, sin_s08, sin_v, cos_v, sin_py018, cos_py018, sin_px016, cos_px016, start });
                    start = false;
                }
            }
        }
        Self { w, h, compact, points }
    }

    pub fn radius(&self) -> f32 {
        if self.compact {
            70.0
        } else {
            (self.w * 0.32).clamp(112.0, 220.0)
        }
    }

    /// Evaluate displaced vertex positions `(x, y, start)` at `time` (exact `autoquest.js` formula).
    pub fn evaluate(&self, time: f32, animated: bool, pointer: Option<&PointerState>, rings: &[ClickRing], out: &mut Vec<(f32, f32, bool)>) {
        out.clear();
        out.reserve(self.points.len());
        let t = if animated { time * 1.65 } else { 0.0 };
        let (st46, ct46) = (t * 0.46).sin_cos();
        let (st31, ct31) = (t * 0.31).sin_cos();
        let (st40, ct40) = (t * 0.40).sin_cos();
        let (st33, ct33) = (t * 0.33).sin_cos();
        let (st82, ct82) = if self.compact { (0.0, 1.0) } else { (t * 0.82).sin_cos() };
        let (st71, ct71) = if self.compact { (0.0, 1.0) } else { (t * 0.71).sin_cos() };
        let r = self.radius();
        let inv_r2 = 1.0 / (r * r);
        let active = pointer.filter(|p| p.active());
        let amp = if self.compact { 5.0 } else { 19.0 };
        let min_d = if self.compact { 18.0 } else { 32.0 };

        for p in &self.points {
            let mut x = p.px + 15.0 * (p.sin_v07 * ct46 + p.cos_v07 * st46) + 7.0 * (p.cos_s * ct31 + p.sin_s * st31);
            let mut y = p.py + 13.0 * (p.cos_s08 * ct40 - p.sin_s08 * st40) + 9.0 * (p.sin_v * ct33 - p.cos_v * st33);
            if !self.compact {
                x += 7.0 * (p.sin_py018 * ct82 + p.cos_py018 * st82);
                y += 6.0 * (p.sin_px016 * ct71 - p.cos_px016 * st71);
            } else {
                x = p.px + (x - p.px) * 0.44;
                y = p.py + (y - p.py) * 0.22;
            }
            if let Some(m) = active {
                let dx = x - m.x;
                let dy = y - m.y;
                let q = 1.0 - (dx * dx + dy * dy) * inv_r2;
                if q > 0.0 {
                    let push = q * q * q * 0.96 * m.amount;
                    x += dx * push;
                    y += dy * push;
                }
            }
            for ring in rings {
                let age = time - ring.at;
                if !(0.0..=1.35).contains(&age) {
                    continue;
                }
                let dx = x - ring.x;
                let dy = y - ring.y;
                let d = dx.hypot(dy);
                let k = (d - age * 335.0) / 58.0;
                if d > 0.0 && k.abs() < 1.0 {
                    let k2 = 1.0 - k * k;
                    let f = amp * (1.0 - age / 1.35) * k2 * k2 / d.max(min_d);
                    x += dx * f;
                    y += dy * f;
                }
            }
            out.push((x, y, p.start));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cycle_holds_one_second_then_eases_with_cosine() {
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
            tint_alpha: 0.75,
        };
        let c0 = look.cycle(0.4);
        assert!(c0.holding && c0.from == SparkleColor::Lapis && c0.to == SparkleColor::Amethyst && c0.u == 0.0);
        let mid = look.cycle(2.0); // 1s hold + 1s of 2s fade = 50%
        assert!(!mid.holding && (mid.u - 0.5).abs() < 1e-4);
        let (front, back) = mid.wipe();
        assert!((front - 0.775).abs() < 1e-4 && (back - 0.225).abs() < 1e-4);
        let c1 = look.cycle(3.2); // second cycle: Amethyst -> Scarlet
        assert!(c1.holding && c1.from == SparkleColor::Amethyst && c1.to == SparkleColor::Scarlet);
    }

    #[test]
    fn contour_mesh_builds_and_reacts_to_motion_cursor_and_clicks() {
        let mesh = ContourMesh::build(880.0, 620.0, false);
        assert!(mesh.points.len() > 500);
        let mut a = vec![];
        let mut b = vec![];
        mesh.evaluate(0.0, true, None, &[], &mut a);
        mesh.evaluate(1.5, true, None, &[], &mut b);
        assert_ne!(a[0], b[0], "animated contours move over time");

        let mut ptr = PointerState::default();
        ptr.follow(a[10].0 + 5.0, a[10].1 + 5.0);
        ptr.amount = 1.0;
        let mut pushed = vec![];
        mesh.evaluate(0.0, false, Some(&ptr), &[], &mut pushed);
        assert_ne!(a[10], pushed[10], "pointer pushes nearby contour points");

        let rings = [ClickRing { x: a[10].0 + 40.0, y: a[10].1, at: 0.0 }];
        let mut rippled = vec![];
        mesh.evaluate(0.12, false, None, &rings, &mut rippled);
        assert_ne!(a[10], rippled[10], "click ripple displaces contour points");
    }

    #[test]
    fn all_sparkle_palettes_and_combos_have_high_contrast() {
        for &a in SparkleColor::ALL {
            for &b in SparkleColor::ALL {
                let look = SparkleLook {
                    colors: if a == b { vec![a] } else { vec![a, b] },
                    fade: true,
                    animate_fade: false,
                    directional: true,
                    direction: 90,
                    duration: 2.0,
                    contours: true,
                    animate_lines: true,
                    cursor_react: true,
                    tint_alpha: 0.62,
                };
                let pal = look.palette(None, 0.34).unwrap();
                assert!(pal.text.contrast(pal.solid) > 7.0);
                assert!(pal.on_accent.contrast(pal.accent) > 3.0);
                assert!(pal.capsule.unwrap().contrast(Color::WHITE) > 12.0);
            }
        }
    }
}
