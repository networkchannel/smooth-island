//! A group of apps: its picture on the bar, and the panel with what is in it.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::Painter;
use smooth_compose::Bitmap;
use smooth_core::color::{Color, Palette};
use smooth_core::groups::Entry;
use smooth_core::i18n::tr;
use smooth_core::tasks::Task;
use smooth_core::{rect, Rect};
use std::rc::Rc;

const PAD: f32 = 12.0;
const HEAD: f32 = 34.0;
const CELL: (f32, f32) = (84.0, 86.0);
const ICON: f32 = 38.0;
/// An app on the pointer, on a small piece of glass.
pub const LIFTED: f32 = 60.0;

/// The picture of an app in a group; its name while there is none.
pub type Mini = (Option<Rc<Bitmap>>, String);
pub fn mini(st: &State, id: &str) -> Mini {
    (st.icon(st.cfg.bar.icons.get(id).map_or(id, |i| i.as_str())), st.app_name(id))
}
pub fn same(a: &[Mini], b: &[Mini]) -> bool {
    let pic = |a: &Mini, b: &Mini| match (&a.0, &b.0) {
        (Some(a), Some(b)) => Rc::ptr_eq(a, b),
        (None, None) => a.1 == b.1,
        _ => false,
    };
    a.len() == b.len() && a.iter().zip(b).all(|(a, b)| pic(a, b))
}

/// Where the small pictures go: rows of two, each in the middle of its line.
fn places(n: usize, r: Rect) -> Vec<Rect> {
    let n = n.min(4);
    if n == 1 {
        return vec![r.center(r.w * 0.6, r.h * 0.6)];
    }
    // Two have the width for themselves; more keep clear of the round corners.
    let (side, gap) = if n == 2 { (r.w * 0.42, r.w * 0.05) } else { (r.w * 0.38, r.w * 0.07) };
    let rows = n.div_ceil(2);
    let top = r.cy() - (rows as f32 * side + (rows - 1) as f32 * gap) / 2.0;
    (0..n)
        .map(|i| {
            let (row, col) = (i / 2, i % 2);
            let here = (n - row * 2).min(2);
            let left = r.cx() - (here as f32 * side + (here - 1) as f32 * gap) / 2.0;
            rect(left + col as f32 * (side + gap), top + row as f32 * (side + gap), side, side)
        })
        .collect()
}

/// `lit`: letting go now drops something into it.
pub fn picture(p: &Painter, c: &Palette, apps: &[Mini], lit: bool, r: Rect) {
    let q = r.h * 0.27;
    let col = if lit { c.accent } else { Color::WHITE };
    let (top, foot) = match (lit, c.dark) {
        (true, _) => (0.55, 0.38),
        (_, true) => (0.18, 0.10),
        (_, false) => (0.78, 0.50),
    };
    p.fill_gradient(r, q, &[(0.0, col.alpha(top)), (1.0, col.alpha(foot))], false);
    let edge = if c.dark { Color::WHITE.alpha(0.24) } else { Color::BLACK.alpha(0.12) };
    p.stroke_gradient(r.inset(0.5, 0.5), q - 0.5, 1.0, &[(0.0, edge), (1.0, edge.alpha(edge.a * 0.35))], false);
    for (a, r) in apps.iter().zip(places(apps.len(), r)) {
        match &a.0 {
            Some(b) => p.image_fit(b, r, 1.0),
            None => letter(p, c, &a.1, r),
        }
    }
}

/// The apps of a group that are on this screen.
pub fn members(st: &State, monitor: isize, id: u32) -> Vec<Task> {
    st.entries(monitor).into_iter().find_map(|e| if let Entry::Group(g, t) = e { (g == id).then_some(t) } else { None }).unwrap_or_default()
}
fn columns(n: usize) -> usize {
    match n {
        0..=2 => 2,
        3 | 5 | 6 => 3,
        4 | 7 | 8 => 4,
        _ => 5,
    }
}
pub fn size(st: &State, ctx: Ctx, id: u32) -> (f32, f32) {
    let n = members(st, ctx.monitor, id).len().max(1);
    let cols = columns(n);
    // Few apps under a long name: the name decides.
    let name = (st.folder_name(id).chars().count() as f32 * 8.5 + 56.0).min(3.0 * CELL.0);
    ((cols as f32 * CELL.0).max(name) + 2.0 * PAD, (2.0 * PAD + HEAD + 4.0 + n.div_ceil(cols) as f32 * CELL.1).min(ctx.h - 90.0))
}

pub fn draw(ui: &mut Ui, id: u32) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let head = a.cut_top(HEAD);
    a.cut_top(4.0);
    let name = st.folder_name(id);
    if st.field == Some(Field::Group) {
        name_field(ui, head);
    } else {
        let w = (ui.p.measure(&name, 15.0, 600).ceil() + 2.0).min(head.w - 56.0);
        let r = head.center(w + 52.0, 30.0);
        let s = ui.spot(r, &name, 11.0, Act::Field(Field::Group));
        s.role = Role::Field;
        s.tip = Some(tr("Rename").into());
        ui.center(&name, r.center(w, 30.0), 15.0, 600, c.text);
        ui.p.icon(g::EDIT, rect(r.right() - 22.0, r.y, 14.0, r.h), 11.0, c.faint);
    }
    let apps = members(st, ui.ctx.monitor, id);
    let unread = st.unread_by_app();
    let cols = columns(apps.len());
    // The lines stand in the middle and fill from the left.
    let left = (a.w - apps.len().min(cols) as f32 * CELL.0) / 2.0;
    for (n, t) in apps.iter().enumerate() {
        let r = rect(a.x + left + (n % cols) as f32 * CELL.0, a.y + (n / cols) as f32 * CELL.1, CELL.0, CELL.1).inset(2.0, 2.0);
        let away = st.lifted.as_deref() == Some(&t.id);
        let (pic, name) = mini(st, &t.id);
        let s = ui.spot(r, &name, 15.0, Act::App(t.id.clone()));
        s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
        s.drag = Some(t.id.clone());
        s.pic = s.drag.clone();
        let count = unread.get(&t.id).copied().unwrap_or(0);
        if count > 0 {
            s.detail = format!("{} {count}", tr("Unread:"));
        }
        let draw = match pic {
            Some(b) if away => Drawn::Icon(b, 0.22),
            Some(b) if count > 0 => Drawn::Badged(b, count),
            Some(b) => Drawn::Icon(b, 1.0),
            None => Drawn::Letter(name.clone()),
        };
        let icon = rect(r.cx() - ICON / 2.0, r.y + 8.0, ICON, ICON);
        ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: false });
        if !t.windows.is_empty() {
            let on = t.windows.contains(&st.active);
            let w = if on { 14.0 } else { 5.0 };
            let col = match (st.alert(t), on) {
                (true, _) => c.warn,
                (_, true) => c.accent,
                _ => c.faint,
            };
            ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, icon.bottom() + 5.0, w, 3.0), draw: Drawn::Dot(col), magnify: false });
        }
        ui.center(&name, rect(r.x + 1.0, r.bottom() - 24.0, r.w - 2.0, 18.0), 11.5, 400, if away { c.faint } else { c.text });
    }
}

/// The name while it is typed: it stays where the title is and grows with what is in it.
fn name_field(ui: &mut Ui, head: Rect) {
    let hint = tr("Name of the group");
    let typed = ui.st.drafts.get(&Field::Group).map(|t| t.display_text()).filter(|t| !t.is_empty());
    let w = (ui.p.measure(typed.as_deref().unwrap_or(hint), 15.0, 400).ceil() + 6.0).min(head.w - 24.0);
    let r = head.center(w + 24.0, 28.0);
    ui.p.fill(r, 9.0, ui.c.text.alpha(0.08));
    let s = ui.spot(r, hint, 9.0, Act::Field(Field::Group));
    s.role = Role::Field;
    s.glow = None;
    ui.edit(r.inset(12.0, 0.0), Field::Group, hint, 15.0);
}

pub fn lifted(ui: &mut Ui, id: &str) {
    let r = ui.p.area();
    ui.picture(&IconRef::App(id.into()), r.center(ICON, ICON));
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn small_pictures_stay_inside_and_apart() {
        let r = rect(3.0, 5.0, 33.0, 33.0);
        for n in 1..=9 {
            let p = places(n, r);
            assert_eq!(p.len(), n.min(4));
            for (i, a) in p.iter().enumerate() {
                assert!(a.x > r.x + 1.5 && a.right() < r.right() - 1.5 && a.y > r.y + 2.0 && a.bottom() < r.bottom() - 2.0);
                assert!(p[..i].iter().all(|b| a.x >= b.right() || a.y >= b.bottom()));
            }
            // As much on the left as on the right, and above as below.
            let (l, t) = (p.iter().map(|a| a.x).fold(99.0, f32::min), p.iter().map(|a| a.y).fold(99.0, f32::min));
            let (e, b) = (p.iter().map(|a| a.right()).fold(0.0, f32::max), p.iter().map(|a| a.bottom()).fold(0.0, f32::max));
            assert!((l + e - 2.0 * r.cx()).abs() < 0.01 && (t + b - 2.0 * r.cy()).abs() < 0.01);
        }
    }
    #[test]
    fn a_panel_has_no_line_with_a_single_app_until_it_must() {
        for (n, cols) in [(1, 2), (2, 2), (3, 3), (4, 4), (5, 3), (6, 3), (7, 4), (8, 4), (9, 5), (12, 5)] {
            assert_eq!(columns(n), cols);
        }
    }
}
