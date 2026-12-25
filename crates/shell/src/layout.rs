//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let order = &st.cfg.bar.order;
    let slot = bar::slot_w(st);
    let bh = bar::bar_h(st);
    let di = st.cfg.bar.dynamic_island && st.cfg.bar.edge == Edge::Bottom;
    if di {
        let pill_rect = {
            let (pw, ph) = match grown {
                Some((Island::Pill, s)) => s,
                _ => bar::size(st, sh, *ctx, Island::Pill),
            };
            let py = if matches!(grown, Some((Island::Pill, _))) {
                6.0
            } else {
                match st.island_visual() {
                    crate::state::IslandMode::Full => 6.0,
                    crate::state::IslandMode::Compact => 4.0,
                    crate::state::IslandMode::Tucked => -6.0,
                }
            };
            rect(((ctx.w - pw) / 2.0).round(), py, pw, ph)
        };
        let bottom_order: Vec<Island> = order.iter().copied().filter(|i| *i != Island::Pill).collect();
        let mid = bottom_order.iter().position(|i| *i == Island::Apps).unwrap_or(0);
        let mut items: Vec<_> = bottom_order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
        let n = st.tasks.len();
        loop {
            let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
            let (least, room) = (16.0 + slot, ctx.w - MARGIN * 2.0 - others);
            ctx.apps = fit_apps(n, slot, least, room);
            if ctx.apps >= n.min(4) && room >= least {
                break;
            }
            let far = |i: &Item<Island>| bottom_order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
            let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
            items.retain(|i| i.kind != out);
        }
        for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
            i.w = bar::size(st, sh, *ctx, Island::Apps).0;
        }
        // Try centering Island::Apps strictly at the horizontal midpoint of the screen.
        let mut placed: Vec<Placed<Island>> = vec![];
        if let Some(ai) = items.iter().position(|i| i.kind == Island::Apps) {
            let apps_x = ((ctx.w - items[ai].w) / 2.0).round();
            let mut left_x = apps_x;
            let mut left_ok = true;
            let mut tmp_left = vec![];
            for item in items[..ai].iter().rev() {
                left_x -= GAP + item.w;
                if left_x < MARGIN {
                    left_ok = false;
                    break;
                }
                tmp_left.push(Placed { kind: item.kind, x: left_x, w: item.w });
            }
            let mut right_x = apps_x + items[ai].w;
            let mut right_ok = true;
            let mut tmp_right = vec![];
            for item in &items[ai + 1..] {
                let x = right_x + GAP;
                right_x = x + item.w;
                if right_x > ctx.w - MARGIN {
                    right_ok = false;
                    break;
                }
                tmp_right.push(Placed { kind: item.kind, x, w: item.w });
            }
            if left_ok && right_ok {
                tmp_left.reverse();
                placed.extend(tmp_left);
                placed.push(Placed { kind: Island::Apps, x: apps_x, w: items[ai].w });
                placed.extend(tmp_right);
            } else {
                placed = row(&items, ctx.w, GAP);
            }
        } else {
            placed = row(&items, ctx.w, GAP);
        }
        if let Some((i, s)) = grown.filter(|g| g.0 != Island::Pill) {
            let at = bottom_order.iter().position(|o| *o == i).unwrap_or(mid);
            let hold = match at.cmp(&mid) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            };
            placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
        }
        let bottom_y = ctx.h - MARGIN;
        let mut out: Vec<(Island, Rect)> = placed
            .into_iter()
            .map(|p| {
                let h = match grown {
                    Some((i, s)) if i == p.kind => s.1,
                    _ => bh,
                };
                (p.kind, rect(p.x, bottom_y - h, p.w, h))
            })
            .collect();
        out.push((Island::Pill, pill_rect));
        return out;
    }
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // The apps take what the others leave.
    let n = st.tasks.len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + GAP).sum();
        let (least, room) = (10.0 + slot, ctx.w - MARGIN * 2.0 - others);
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    let mut placed = row(&items, ctx.w, GAP);
    if let Some((i, s)) = grown {
        // A panel stays over its island, and one from the side opens away from the pill.
        let at = order.iter().position(|o| *o == i).unwrap_or(mid);
        let hold = match at.cmp(&mid) {
            Ordering::Less => 1.0,
            Ordering::Equal => 0.5,
            Ordering::Greater => 0.0,
        };
        placed = grow(&placed, i, s.0, hold, ctx.w, GAP, MARGIN);
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - MARGIN - bar::PILL_H / 2.0 } else { MARGIN + bar::PILL_H / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { bar::PILL_H } else { bh };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::size(st, sh, *ctx, Island::Pill).1,
            _ => bh,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let x = (from.cx() - s.0 / 2.0).clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN));
    let top_from = st.cfg.bar.edge == Edge::Top || (st.cfg.bar.dynamic_island && from.cy() < ctx.h / 2.0);
    let bottom = ctx.h - MARGIN - bar::PILL_H;
    let y = if top_from { from.bottom().max(MARGIN + bar::PILL_H - 3.0) + gap } else { from.y.min(bottom + 3.0) - gap - s.1 };
    rect(x, y.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    if if bottom { y > ctx.h - STRIP } else { y < STRIP } {
        return above(st, ctx, rect(x, if bottom { ctx.h - STRIP } else { STRIP }, 0.0, 0.0), s, 4.0);
    }
    let top = if y + s.1 > ctx.h - MARGIN { y - s.1 } else { y };
    rect(x.clamp(MARGIN, (ctx.w - s.0 - MARGIN).max(MARGIN)), top.clamp(MARGIN, (ctx.h - s.1 - MARGIN).max(MARGIN)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, french: false, polish: false };
        (Ctx { apps: 0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        st.cfg.bar.order = Island::ALL.to_vec();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
    #[test]
    fn dynamic_island_top_and_centered_apps_bottom() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.dynamic_island = true;
        st.cfg.bar.adaptive_island = true;
        st.cfg.bar.order = vec![Island::Disk, Island::Memory, Island::Cpu, Island::Apps, Island::Status, Island::Ai];
        let v = islands(&st, &sh, &mut ctx, None);
        let pill = v.iter().find(|x| x.0 == Island::Pill).unwrap().1;
        let apps = v.iter().find(|x| x.0 == Island::Apps).unwrap().1;
        assert_eq!(pill.y, 6.0);
        assert!((pill.cx() - 960.0).abs() <= 1.0);
        assert!((apps.cx() - 960.0).abs() <= 1.0);
        assert!(apps.bottom() > 1060.0);
        st.island_mode = crate::state::IslandMode::Compact;
        let compact = islands(&st, &sh, &mut ctx, None).into_iter().find(|x| x.0 == Island::Pill).unwrap().1;
        assert_eq!(compact.y, 4.0);
        assert_eq!(compact.h, 26.0);
        st.island_mode = crate::state::IslandMode::Tucked;
        let tucked = islands(&st, &sh, &mut ctx, None).into_iter().find(|x| x.0 == Island::Pill).unwrap().1;
        assert_eq!(tucked.y, -6.0);
        assert_eq!(tucked.h, 16.0);
    }
}
