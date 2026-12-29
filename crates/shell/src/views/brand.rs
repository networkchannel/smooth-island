//! The services that play in a browser, on tiles like the icons of apps.
use crate::ui::*;
use smooth_core::color::{rgb, Color};
use smooth_core::service::Service;
use smooth_core::{rect, Rect};

/// `round`: the corners; half the height makes a disc.
pub fn tile(ui: &Ui, s: &Service, r: Rect, round: f32) {
    let ink = rgb(s.ink);
    ui.p.fill_gradient(r, round, &[(0.0, rgb(s.tile.0)), (1.0, rgb(s.tile.1))], false);
    // In a disc the corners of the mark would touch the edge.
    let k = r.h * s.size * if round > r.h * 0.4 { 0.86 } else { 1.0 };
    ui.p.mark(s.path, r.center(k, k), ink);
    if !s.word.is_empty() {
        let size = r.h
            * match s.word.chars().count() {
                1 | 2 => 0.46,
                3 => 0.36,
                _ => 0.29,
            };
        // A mark goes above or below its letters, and brings the room for that with it.
        ui.center(
            s.word,
            rect(
                r.x,
                r.y + if s.word == "D+" {
                    r.h * 0.07
                } else if s.path.is_empty() {
                    0.0
                } else {
                    -r.h * 0.05
                },
                r.w,
                r.h,
            ),
            size,
            700,
            ink,
        );
    }
    ui.p.stroke(r, round, 0.75, Color::WHITE.alpha(0.12));
}
/// Who plays: the service if it is known, or else the program.
pub fn player(ui: &Ui, app: &str, s: Option<&Service>, r: Rect) {
    match s {
        Some(s) => tile(ui, s, r, r.h * 0.26),
        None => ui.picture(&crate::state::IconRef::App(app.into()), r),
    }
}
