//! The panels that open above the smaller islands.
use super::bar::*;
use crate::state::*;
use crate::ui::*;
use smooth_core::color::Color;
use smooth_core::config::{Count, Island, Seat};
use smooth_core::date::{Date, DAY};
use smooth_core::groups::Entry;
use smooth_core::i18n::{capital, plural, span, tr, weekday, weekday_short};
use smooth_core::usage::{seats, Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::discord::{Action, Voice};
use smooth_platform::media::{Button, Cmd, Player};
use smooth_platform::stats::{By, Gpu};
use smooth_platform::wins::Win;

const PAD: f32 = 18.0;
/// The heading of a panel.
const TITLE: f32 = 38.0;
/// The load of the last minutes.
const PAST: f32 = 136.0;
const TOP: usize = 6;
/// One program in a list.
const LINE_H: f32 = 36.0;
/// The parts of the graphics card, and its memory.
const PARTS: f32 = 62.0;
const VRAM: f32 = 58.0;
/// A row of buttons below the windows of an app.
const KEYS: f32 = 44.0;
/// One window among those of an app.
pub const PREVIEW: (f32, f32) = (230.0, 170.0);

pub fn size(st: &State, ctx: Ctx, w: &What) -> (f32, f32) {
    let max = ctx.h - 90.0;
    match w {
        What::Weather => (400.0, 396.0),
        What::Windows(id) => {
            let n = st.windows_on(id, ctx.monitor).len().max(1);
            let cols = n.min(4) as f32;
            let rows = preview_player(st, id).is_some() as u8 + !st.discord_on(id, ctx.monitor).is_empty() as u8;
            (cols * 236.0 + 20.0, (n.div_ceil(4) as f32 * 176.0 + 20.0 + rows as f32 * KEYS).min(max))
        }
        What::Widget(i) => match i {
            Island::Memory | Island::Cpu | Island::Gpu => {
                let parts = if *i == Island::Gpu { PARTS + VRAM + 2.0 * GAP } else { 0.0 };
                let first = if *i == Island::Memory { 84.0 } else { PAST };
                (360.0, (PAD * 2.0 + TITLE + first + GAP + parts + SECTION + TOP as f32 * LINE_H).min(max))
            }
            Island::Network => (340.0, PAD * 2.0 + TITLE + 150.0 + 66.0),
            Island::Disk => (340.0, PAD * 2.0 + TITLE + 4.0 + st.stats.disks.len().max(1) as f32 * 72.0 + 40.0),
            Island::Ai => (404.0, (PAD * 2.0 + TITLE + 4.0 + if plans(st).next().is_none() { 210.0 } else { plans_height(st) }).min(max)),
            Island::Github => (400.0, 268.0),
            Island::ScreenTime => (360.0, PAD * 2.0 + TITLE + 60.0 + 138.0 + GAP + SECTION + 6.0 * LINE_H),
            Island::Wallpaper => (440.0, 468.0f32.min(max)),
            Island::Apps => {
                let n = st.entries(ctx.monitor).len().saturating_sub(ctx.apps).max(1);
                (n.min(5) as f32 * 84.0 + 24.0, (n.div_ceil(5) as f32 * 86.0 + 24.0).min(max))
            }
            _ => (300.0, 200.0),
        },
        _ => (300.0, 200.0),
    }
}

fn title(ui: &mut Ui, a: &mut Rect, glyph: char, s: &str, right: &str) {
    let mut h = a.cut_top(TITLE - 10.0);
    a.cut_top(10.0);
    ui.chip(h.cut_left(28.0), glyph, ui.c.accent);
    h.cut_left(10.0);
    let w = ui.p.measure(right, 12.5, 400) + 4.0;
    ui.right(right, h.cut_right(w), 12.5, 400, ui.c.dim);
    ui.text(s, h, 15.0, 600, ui.c.text);
}

pub fn draw(ui: &mut Ui, w: &What) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    let i = match w {
        What::Weather => return weather(ui, a),
        What::Windows(id) => return app_windows(ui, id),
        What::Carried(h) => {
            if let Some(w) = st.wins.iter().find(|w| w.hwnd == *h) {
                preview(ui, w, ui.p.area(), false, None);
            }
            return;
        }
        What::Widget(i) => *i,
        _ => return,
    };
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            title(ui, &mut a, g::MEMORY, tr("Memory"), &format!("{} / {}", bytes(s.mem_used), bytes(s.mem_total)));
            big(ui, &mut a, v, tr("in use"));
            top(ui, a, By::Memory);
        }
        Island::Cpu | Island::Gpu => {
            let (name, v, past, by) =
                if i == Island::Cpu { (tr("Processor"), st.stats.cpu, &st.cpu, By::Cpu) } else { (tr("Graphics card"), st.stats.gpu.unwrap_or(0.0), &st.gpu, By::Gpu(st.gpu_part)) };
            title(ui, &mut a, if i == Island::Cpu { g::CPU } else { g::GPU }, name, "");
            let r = a.cut_top(PAST);
            a.cut_top(GAP);
            ui.card(r);
            let col = load_color(&c, v);
            let mut head = rect(r.x + 16.0, r.y + 12.0, r.w - 32.0, 40.0);
            // What was measured, without the time before the start.
            let n = past.len().max(1) as f32;
            let (mean, peak) = (past.iter().sum::<f32>() / n, past.iter().copied().fold(0.0, f32::max));
            for (name, x) in [(tr("Peak"), peak), (tr("Average"), mean)] {
                let w = ui.p.measure(name, 11.0, 400).max(ui.p.measure("88%", 14.0, 600)).ceil() + 2.0;
                let q = head.cut_right(w);
                ui.right(name, rect(q.x, q.y + 3.0, q.w, 14.0), 11.0, 400, c.dim);
                ui.right(&percent(x), rect(q.x, q.y + 18.0, q.w, 18.0), 14.0, 600, c.text);
                head.cut_right(18.0);
            }
            ui.text(&percent(v), head, 32.0, 600, c.text);
            let list: Vec<f32> = past.iter().copied().collect();
            history(ui, rect(r.x + 14.0, r.y + 60.0, r.w - 28.0, r.h - 74.0), &[(list, col)]);
            if i == Island::Gpu {
                parts(ui, &mut a);
            }
            top(ui, a, by);
        }
        Island::Network => {
            title(ui, &mut a, super::bar::net_glyph(st), tr("Network"), if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name });
            let r = a.cut_top(138.0);
            a.cut_top(12.0);
            ui.card(r);
            let peak = st.traffic.iter().flat_map(|t| [t.0, t.1]).fold(64.0 * 1024.0, f32::max);
            let lines = [(0, c.accent), (1, c.good)].map(|(k, col)| (st.traffic.iter().map(|t| if k == 0 { t.0 } else { t.1 } / peak).collect::<Vec<f32>>(), col));
            history(ui, rect(r.x + 14.0, r.y + 22.0, r.w - 28.0, r.h - 38.0), &lines);
            ui.right(&speed(peak as f64), rect(r.x, r.y + 5.0, r.w - 10.0, 14.0), 10.5, 400, c.faint);
            for (r, (l, v, col)) in a.columns(2, 10.0).into_iter().zip([(tr("Download"), st.stats.down, c.accent), (tr("Upload"), st.stats.up, c.good)]) {
                ui.card(r);
                ui.p.circle(r.x + 17.0, r.y + 21.0, 4.0, col);
                ui.text(l, rect(r.x + 28.0, r.y + 11.0, r.w - 34.0, 18.0), 12.0, 400, c.dim);
                ui.text(&speed(v), rect(r.x + 14.0, r.y + 31.0, r.w - 20.0, 22.0), 15.0, 600, c.text);
            }
        }
        Island::Disk => {
            let right = if st.stats.disks.is_empty() { String::new() } else { format!("{} {}", bytes(disk_totals(st).0), tr("free")) };
            title(ui, &mut a, g::DISK, tr("Disks"), &right);
            a.cut_top(4.0);
            for d in &st.stats.disks {
                let r = a.cut_top(72.0).inset(0.0, 4.0);
                ui.card(r);
                let mut q = r.inset(14.0, 11.0);
                let name = if d.label.is_empty() { format!("{} {}:", tr("Disk"), d.letter) } else { format!("{} ({}:)", d.label, d.letter) };
                let mut t = q.cut_top(20.0);
                ui.right(&format!("{} · {}", tr("{} active").replace("{}", &percent(d.busy)), tr("{} free").replace("{}", &bytes(d.free))), t.cut_right(180.0), 12.0, 400, c.dim);
                ui.text(&name, t, 13.0, 600, c.text);
                let b = rect(q.x, q.bottom() - 10.0, q.w, 7.0);
                let v = 1.0 - d.free as f32 / d.total.max(1) as f32;
                ui.meter(b, v, disk_color(&c, d.free, d.total));
                ui.spot(r, &name, CARD, Act::Url(format!("{}:\\", d.letter)));
            }
            a.cut_top(6.0);
            ui.button(a.cut_top(34.0), None, tr("Free up space"), Kind::Normal, Act::Url("ms-settings:storagesense".into()));
        }
        Island::Ai => limits(ui, a),
        Island::Github => github(ui, a),
        Island::ScreenTime => screen(ui, a),
        Island::Wallpaper => {
            title(ui, &mut a, g::PICTURE, tr("Wallpaper"), "");
            a.cut_top(4.0);
            let foot = a.cut_bottom(34.0);
            a.cut_bottom(10.0);
            ui.button(foot, None, tr("Personalisation"), Kind::Normal, Act::Url("ms-settings:personalization-background".into()));
            ui.out.body = Some((a, st.wallpapers.len().div_ceil(3) as f32 * 88.0));
        }
        Island::Apps => {
            let entries = st.entries(ui.ctx.monitor);
            let rest = &entries[ui.ctx.apps.min(entries.len())..];
            for (n, e) in rest.iter().enumerate() {
                let r = rect(12.0 + (n % 5) as f32 * 84.0, 12.0 + (n / 5) as f32 * 86.0, 84.0, 86.0).inset(2.0, 2.0);
                let (icon, tasks) = (rect(r.cx() - 18.0, r.y + 12.0, 36.0, 36.0), e.tasks());
                let name = match e {
                    Entry::App(t) => {
                        let name = st.app_name(&t.id);
                        ui.spot(r, &name, 14.0, Act::App(t.id.clone())).alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
                        ui.picture(&IconRef::App(t.id.clone()), icon);
                        name
                    }
                    Entry::Group(id, _) => {
                        let name = st.folder_name(*id);
                        ui.spot(r, &name, 14.0, Act::Open(What::Group(*id))).alt = Act::Open(What::Menu(Menu::Group(*id)));
                        let apps: Vec<_> = tasks.iter().take(4).map(|t| super::group::mini(st, &t.id)).collect();
                        super::group::picture(ui.p, &c, &apps, false, icon);
                        name
                    }
                };
                ui.center(&name, rect(r.x + 4.0, r.bottom() - 26.0, r.w - 8.0, 18.0), 11.5, 400, c.text);
                if tasks.iter().any(|t| !t.windows.is_empty()) {
                    let col = if tasks.iter().any(|t| st.alert(t)) { c.warn } else { c.accent };
                    ui.p.fill(rect(r.cx() - 3.0, r.y + 51.0, 6.0, 3.0), 1.5, col);
                }
            }
        }
        _ => {}
    }
}

/// Lines of the last minutes, from left to right, each with a dot where it is now.
fn history(ui: &Ui, a: Rect, lines: &[(Vec<f32>, Color)]) {
    let c = ui.c;
    for y in [0.0, 0.5, 1.0] {
        ui.p.fill(rect(a.x, a.y + (a.h - 1.0) * y, a.w, 1.0), 0.0, c.line.alpha(c.line.a * 0.6));
    }
    for (list, col) in lines {
        // Nothing is known of the time before the start, so the line begins later.
        let w = a.w * (list.len().saturating_sub(1) as f32 / 59.0).min(1.0);
        ui.p.chart(rect(a.right() - w, a.y, w, a.h), list, 2.0, *col, true);
        let y = a.bottom() - list.last().copied().unwrap_or(0.0).clamp(0.0, 1.0) * a.h;
        ui.p.circle(a.right(), y, 6.5, col.alpha(0.25));
        ui.p.circle(a.right(), y, 3.2, col.mix(Color::WHITE, 0.35));
    }
}

fn big(ui: &mut Ui, a: &mut Rect, v: f32, what: &str) {
    let c = ui.c;
    let r = a.cut_top(84.0);
    a.cut_top(GAP);
    ui.card(r);
    let mut q = r.inset(16.0, 0.0);
    let ring = q.cut_left(56.0);
    ui.p.ring(ring.cx(), ring.cy(), 25.0, 7.0, v, load_color(&c, v), c.track);
    q.cut_left(16.0);
    ui.text(&percent(v), rect(q.x, q.cy() - 27.0, q.w, 34.0), 28.0, 600, c.text);
    ui.text(what, rect(q.x, q.cy() + 8.0, q.w, 18.0), 12.5, 400, c.dim);
    let (used, total) = (ui.st.stats.mem_used, ui.st.stats.mem_total);
    let free = bytes(total.saturating_sub(used));
    ui.right(&free, rect(q.x, q.cy() - 22.0, q.w, 24.0), 17.0, 600, c.text);
    ui.right(tr("free"), rect(q.x, q.cy() + 8.0, q.w, 18.0), 12.5, 400, c.dim);
}

/// Small loads with a digit after the point, or everything would be 0%.
fn share(v: f32) -> String {
    let p = v * 100.0;
    let s = if p < 9.95 { format!("{p:.1}") } else { format!("{p:.0}") };
    smooth_core::i18n::percent(if smooth_core::i18n::decimal_comma() { s.replace('.', ",") } else { s })
}
/// What the graphics card is busy with. Each part can be chosen, and the programs below are then listed by it.
fn parts(ui: &mut Ui, a: &mut Rect) {
    let (st, c) = (ui.st, ui.c);
    let w = st.stats.work;
    let mut list = vec![(if w.compute.is_some() { "3D" } else { tr("3D and compute") }, w.draw, Gpu::Draw)];
    list.extend(w.compute.map(|v| (tr("Compute"), v, Gpu::Compute)));
    list.extend([(tr("Video"), w.video, Gpu::Video), (tr("Copying"), w.copy, Gpu::Copy)]);
    let row = a.cut_top(PARTS);
    a.cut_top(GAP);
    for ((name, v, part), r) in list.iter().zip(row.columns(list.len(), 8.0)) {
        let mut q = part_card(ui, r, name, *part);
        ui.text(name, q.cut_top(15.0), 11.0, 400, c.dim);
        ui.text(&percent(*v), q.cut_top(22.0), 16.0, 600, c.text);
        ui.meter(q.cut_bottom(4.0), *v, load_color(&c, *v));
    }
    let r = a.cut_top(VRAM);
    a.cut_top(GAP);
    let name = tr("Video memory");
    let mut q = part_card(ui, r, name, Gpu::Memory);
    let mut line = q.cut_top(20.0);
    let Some(m) = &st.stats.vram else { return ui.text(name, line, 12.5, 600, c.text) };
    let size = format!("{} / {}", bytes(m.used), bytes(m.total));
    ui.right(&size, line.cut_right(ui.p.measure(&size, 12.5, 600) + 4.0), 12.5, 600, c.text);
    ui.text(name, line.cut_left(ui.p.measure(name, 12.5, 600) + 8.0), 12.5, 600, c.text);
    ui.text(&m.card, line, 11.5, 400, c.faint);
    let v = m.used as f32 / m.total.max(1) as f32;
    ui.meter(q.cut_bottom(6.0), v, load_color(&c, v));
}
/// Choosing the chosen one again goes back to the whole card.
fn part_card(ui: &mut Ui, r: Rect, name: &str, part: Gpu) -> Rect {
    let on = ui.st.gpu_part == part;
    ui.card(r);
    if on {
        ui.p.fill(r, CARD, ui.c.accent.alpha(0.16));
        ui.p.stroke(r.inset(0.75, 0.75), CARD - 0.75, 1.5, ui.c.accent.alpha(0.75));
    }
    ui.spot(r, name, CARD, Act::GpuPart(if on { Gpu::All } else { part })).role = Role::Radio(on);
    r.inset(10.0, 9.0)
}

/// Programs with what they take, and a bar behind each to compare them at a glance.
fn programs(ui: &mut Ui, mut a: Rect, list: &[(String, f32, String)]) {
    let c = ui.c;
    let most = list.iter().map(|p| p.1).fold(0.0, f32::max);
    for (id, v, shown) in list {
        if a.h < LINE_H {
            break;
        }
        let r = a.cut_top(LINE_H).inset(0.0, 2.0);
        if most > 0.0 && *v > 0.0 {
            ui.p.fill_gradient(rect(r.x, r.y, (r.w * v / most).max(20.0), r.h), 10.0, &[(0.0, c.accent.alpha(0.08)), (1.0, c.accent.alpha(0.26))], true);
        }
        let mut q = r.inset(6.0, 0.0);
        ui.picture(&IconRef::App(id.clone()), q.cut_left(24.0).center(22.0, 22.0));
        q.cut_left(10.0);
        ui.right(shown, q.cut_right(74.0), 12.5, 600, c.text);
        ui.text(&ui.st.app_name(id), q, 13.0, 400, c.text);
    }
}
fn top(ui: &mut Ui, mut a: Rect, by: By) {
    let st = ui.st;
    let (what, part) = match by {
        By::Memory => (tr("Takes the most memory"), ""),
        By::Cpu => (tr("Works the hardest"), ""),
        By::Gpu(Gpu::Memory) => (tr("Takes the most video memory"), ""),
        By::Gpu(part) => (
            tr("Uses the graphics card the most"),
            match part {
                Gpu::Draw => "3D",
                Gpu::Compute => tr("Compute"),
                Gpu::Video => tr("Video"),
                Gpu::Copy => tr("Copying"),
                _ => "",
            },
        ),
    };
    let inner = (a.h - SECTION).max(0.0);
    let r = ui.section(&mut a, inner, None, what, part);
    let list: Vec<_> = st
        .top
        .iter()
        .take(TOP)
        .map(|p| {
            let (v, shown) = match by {
                By::Memory => (p.memory as f32, bytes(p.memory)),
                By::Gpu(Gpu::Memory) => (p.vram as f32, bytes(p.vram)),
                By::Cpu => (p.cpu, share(p.cpu)),
                By::Gpu(_) => (p.gpu, share(p.gpu)),
            };
            (p.exe.clone(), v, shown)
        })
        .collect();
    if list.is_empty() && matches!(by, By::Gpu(p) if p != Gpu::All) {
        ui.center(tr("Nothing uses it right now"), r, 12.5, 400, ui.c.faint);
    }
    programs(ui, r, &list);
}

fn weather(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let Some(w) = &st.weather else { return };
    let town = st.cfg.weather.town.as_ref().map_or("", |t| t.name.as_str());
    let mut h = a.cut_top(64.0);
    ui.p.text(sky_glyph(w.sky, w.day), h.cut_left(60.0), Ui::style(42.0, 400, c.text, smooth_compose::Align::Left));
    h.cut_left(8.0);
    ui.text(&degrees(st, w.temp), h.cut_left(84.0), 38.0, 600, c.text);
    ui.right(town, rect(h.x, h.y + 10.0, h.w, 22.0), 15.0, 600, c.text);
    ui.right(sky_name(w.sky), rect(h.x, h.y + 32.0, h.w, 18.0), 12.5, 400, c.dim);
    a.cut_top(8.0);
    let row = a.cut_top(24.0).columns(3, 4.0);
    for (r, (l, v)) in
        row.into_iter().zip([(tr("Feels like"), degrees(st, w.feels)), (tr("Wind"), format!("{:.0} {}", w.wind, tr("km/h"))), (tr("Humidity"), smooth_core::i18n::percent(w.humidity.round()))])
    {
        let lw = ui.p.measure(l, 12.0, 400) + 5.0;
        ui.text(l, r, 12.0, 400, c.faint);
        ui.text(&v, rect(r.x + lw, r.y, r.w - lw, r.h), 12.0, 600, c.dim);
    }
    a.cut_top(10.0);
    let hours = a.cut_top(92.0);
    ui.card(hours);
    for (r, (h, t, s, rain)) in hours.inset(8.0, 8.0).columns(7, 0.0).into_iter().zip(w.hours.iter().step_by(2)) {
        ui.center(&st.clock(*h as i64 * 60), rect(r.x, r.y, r.w, 16.0), 10.8, 400, c.faint);
        ui.p.text(sky_glyph(*s, (6..21).contains(h)), rect(r.x, r.y + 18.0, r.w, 24.0), Ui::style(17.0, 400, c.text, smooth_compose::Align::Center));
        ui.center(&degrees(st, *t), rect(r.x, r.y + 43.0, r.w, 18.0), 13.0, 600, c.text);
        ui.center(&if *rain >= 10.0 { smooth_core::i18n::percent(rain.round()) } else { String::new() }, rect(r.x, r.y + 61.0, r.w, 14.0), 10.5, 400, c.accent);
    }
    a.cut_top(10.0);
    let (lo, hi) = w.days.iter().take(5).fold((f32::MAX, f32::MIN), |m, d| (m.0.min(d.1), m.1.max(d.2)));
    let days = a.cut_top(5.0 * 27.0 + 16.0);
    ui.card(days);
    let mut days = days.inset(14.0, 8.0);
    for (n, (d, l, h, s)) in w.days.iter().take(5).enumerate() {
        let mut r = days.cut_top(27.0);
        let name = if n == 0 { tr("Today").to_string() } else { capital(weekday(d.weekday())) };
        ui.text(&name, r.cut_left(94.0), 13.0, 400, c.text);
        ui.p.text(sky_glyph(*s, true), r.cut_left(34.0), Ui::style(15.0, 400, c.text, smooth_compose::Align::Center));
        ui.right(&degrees(st, *l), r.cut_left(38.0), 12.5, 400, c.dim);
        ui.right(&degrees(st, *h), r.cut_right(36.0), 12.5, 600, c.text);
        let b = rect(r.x + 10.0, r.cy() - 2.5, r.w - 14.0, 5.0);
        let k = (hi - lo).max(1.0);
        ui.p.fill(b, 2.5, c.track);
        ui.p.fill_gradient(rect(b.x + b.w * (l - lo) / k, b.y, (b.w * (h - l) / k).max(5.0), 5.0), 2.5, &[(0.0, c.accent), (1.0, c.warn)], true);
    }
}
pub fn sky_name(s: smooth_core::feeds::Sky) -> &'static str {
    use smooth_core::feeds::Sky::*;
    match s {
        Clear => tr("Clear"),
        Partly => tr("Partly cloudy"),
        Cloudy => tr("Cloudy"),
        Fog => tr("Fog"),
        Rain => tr("Rain"),
        Snow => tr("Snow"),
        Storm => tr("Storm"),
    }
}

/// What a limit is on, in words.
pub fn window_name(w: &Window) -> String {
    match w.length / DAY {
        _ if !w.label.is_empty() => &w.label,
        _ if w.length == 0 => tr("Limit"),
        0 | 1 => tr("Session"),
        2..=10 => tr("Week"),
        _ => tr("Month"),
    }
    .to_string()
}
/// The accounts of the panel.
fn plans(st: &State) -> impl Iterator<Item = &Plan> {
    st.accounts.iter().zip(seats(&st.cfg.ai, &st.accounts)).filter(|x| x.1 != Seat::Hidden).map(|x| x.0)
}
const HEAD: f32 = 30.0;
const LIMIT: f32 = 44.0;
const LINE: f32 = 20.0;
/// The worst that is about to happen to an account.
fn trouble(p: &Plan, now: i64) -> Option<String> {
    let soon = p.windows.iter().filter(|w| w.used < 99.5).filter_map(|w| Some((w.runs_out(now)?, w)));
    soon.min_by_key(|s| s.0).map(|(s, w)| format!("{}: {}", window_name(w), tr("at this pace runs out in {}").replace("{}", &span(s))))
}
fn plan_height(p: &Plan, now: i64) -> f32 {
    let lines = trouble(p, now).is_some() as u8 + (p.spare > 0) as u8;
    26.0 + HEAD + p.windows.len() as f32 * LIMIT + lines as f32 * LINE
}
fn plans_height(st: &State) -> f32 {
    // The scroll extent and the space reserved by size() must agree. A gap
    // belongs between cards, never after the last one.
    let now = utc(st);
    plans(st).enumerate().map(|(i, p)| plan_height(p, now) + if i == 0 { 0.0 } else { GAP }).sum()
}

fn limits(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let gear = rect(a.right() - 30.0, a.y - 1.0, 30.0, 30.0);
    let what = if st.cfg.ai.count == Count::Left { tr("what is left") } else { tr("what is used") };
    let w = 38.0 + ui.p.measure(tr("AI limits"), 15.0, 600) + 9.0;
    ui.text(what, rect(a.x + w, a.y + 1.0, a.w - w - 34.0, TITLE - 10.0), 12.5, 400, ui.c.faint);
    title(ui, &mut a, g::BOLT, tr("AI limits"), "");
    ui.round_button(gear, g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::Ai)));
    a.cut_top(4.0);
    if plans(st).next().is_none() {
        let foot = a.cut_bottom(36.0);
        ui.empty(a, g::BOLT, tr("No numbers yet"), tr("Choose where they should come from"));
        ui.button(foot, None, tr("Choose sources"), Kind::Normal, Act::Open(What::Settings(Page::Ai)));
        return;
    }
    ui.out.body = Some((a, plans_height(st)));
}
fn plan(ui: &mut Ui, r: Rect, p: &Plan) {
    let (st, c, now) = (ui.st, ui.c, utc(ui.st));
    ui.card(r);
    let mut q = r.inset(15.0, 13.0);
    let mut h = q.cut_top(HEAD).inset(0.0, 1.0);
    h.h = 22.0;
    // The program of that service lends its icon, if it is here.
    let app = st.maker_app(&p.maker);
    let icon = h.cut_left(22.0);
    match app {
        Some(a) => ui.picture(&IconRef::App(a.id.clone()), icon),
        None => letter(ui.p, &c, &p.maker, icon),
    }
    h.cut_left(9.0);
    if now - p.seen > 1800 {
        let old = tr("Last seen {} ago").replace("{}", &span(now - p.seen));
        let w = ui.p.measure(&old, 11.5, 400) + 4.0;
        ui.right(&old, h.cut_right(w), 11.5, 400, c.faint);
    }
    let w = ui.p.measure(&p.name, 14.0, 600).min(h.w) + 7.0;
    ui.text(&p.name, h.cut_left(w), 14.0, 600, c.text);
    if p.name != p.maker {
        ui.text(&p.maker, h, 12.0, 400, c.faint);
    }
    for w in &p.windows {
        let mut l = q.cut_top(LIMIT);
        let w = w.current(now);
        let v = w.used / 100.0;
        let shown = st.cfg.ai.shown(v);
        let mut t = l.cut_top(20.0);
        ui.right(&percent(shown), t.cut_right(42.0), 13.0, 600, if v > 0.8 { load_color(&c, v) } else { c.text });
        let left = w.resets_at - now;
        let when = match left {
            _ if w.resets_at == 0 => String::new(),
            1.. => tr("resets in {}").replace("{}", &span(left)),
            _ => tr("just reset").into(),
        };
        let long = ui.p.measure(&when, 12.0, 400) + 6.0;
        ui.right(&when, t.cut_right(long), 12.0, 400, c.faint);
        ui.text(&window_name(&w), t, 13.0, 400, c.dim);
        let bar = rect(l.x, l.y + 5.0, l.w, 7.0);
        ui.p.fill(bar, 3.5, load_track(&c, v));
        if shown > 0.0 {
            let col = load_color(&c, v);
            ui.p.fill_gradient(rect(bar.x, bar.y, (bar.w * shown.min(1.0)).max(7.0), 7.0), 3.5, &[(0.0, col.mix(Color::BLACK, 0.12)), (1.0, col.mix(Color::WHITE, 0.22))], true);
        }
        // Where an even pace would be by now.
        if let Some(g) = w.gone(now) {
            let x = bar.x + bar.w * st.cfg.ai.shown(g);
            ui.p.fill(rect(x.clamp(bar.x + 1.0, bar.right() - 3.0), bar.y - 2.0, 2.0, 11.0), 1.0, c.text.alpha(0.55));
        }
    }
    if let Some(t) = trouble(p, now) {
        ui.text(&t, q.cut_top(LINE), 12.0, 400, c.warn);
    }
    if p.spare > 0 {
        ui.text(&plural(p.spare as u64, "reset left to use", "resets left to use"), q.cut_top(LINE), 12.0, 400, c.dim);
    }
}

fn github(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let user = &st.cfg.feeds.github;
    title(ui, &mut a, g::CODE, "GitHub", user);
    if user.is_empty() || st.github.is_empty() {
        ui.empty(rect(a.x, a.y, a.w, a.h - 46.0), g::CODE, if user.is_empty() { tr("Whose contributions?") } else { tr("Nothing to show yet") }, tr("Enter a user name in settings"));
        ui.button(a.cut_bottom(36.0), None, tr("Open settings"), Kind::Normal, Act::Open(What::Settings(Page::Feeds)));
        return;
    }
    let today = st.today();
    let sum = |n: i64| st.github.iter().filter(|d| d.0 > today.add(-n) && d.0 <= today).map(|d| d.2 as u64).sum::<u64>();
    let row = a.cut_top(56.0).columns(3, 8.0);
    for (r, (l, v)) in row.into_iter().zip([(tr("Today"), sum(1)), (tr("Week"), sum(7)), (tr("Streak"), streak(st, today))]) {
        ui.card(r);
        ui.text(&v.to_string(), rect(r.x + 13.0, r.y + 7.0, r.w - 20.0, 24.0), 18.0, 600, c.text);
        ui.text(l, rect(r.x + 13.0, r.y + 31.0, r.w - 20.0, 16.0), 11.5, 400, c.dim);
    }
    a.cut_top(12.0);
    let weeks = 24;
    let first = today.week_start(st.cfg.general.week_starts_monday).add(-(weeks - 1) * 7);
    let cell = (a.w + 3.0) / weeks as f32;
    for d in &st.github {
        let n = d.0.days() - first.days();
        if n >= 0 && d.0 <= today {
            ui.p.fill(rect(a.x + (n / 7) as f32 * cell, a.y + (n % 7) as f32 * cell, cell - 3.0, cell - 3.0), 3.4, level_color(&c, d.1));
        }
    }
    let area = rect(a.x, a.y, a.w, 7.0 * cell);
    ui.spot(area, tr("Open profile"), 6.0, Act::Url(format!("https://github.com/{user}"))).glow = None;
}
fn streak(st: &State, today: Date) -> u64 {
    let n = |d: Date| st.github.iter().find(|x| x.0 == d).map_or(0, |x| x.2);
    // Today does not break the streak until it is over.
    let start = if n(today) > 0 { 0 } else { 1 };
    (start..400i64).take_while(|i| n(today.add(-i)) > 0).count() as u64
}

fn screen(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let today = st.today();
    let day = today.add(st.screen_day);
    let mut h = a.cut_top(TITLE - 10.0);
    a.cut_top(10.0);
    ui.chip(h.cut_left(28.0), g::SCREEN, c.accent);
    h.cut_left(10.0);
    if st.screen_day < 0 {
        ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::RIGHT, tr("Next day"), Act::ScreenDay(st.screen_day + 1));
    } else {
        h.cut_right(30.0);
    }
    ui.icon_button(h.cut_right(30.0).center(28.0, 28.0), g::LEFT, tr("Previous day"), Act::ScreenDay(st.screen_day - 1));
    let name = match st.screen_day {
        0 => tr("Today").to_string(),
        -1 => tr("Yesterday").to_string(),
        _ => smooth_core::i18n::long_date(day),
    };
    ui.text(tr("Screen time"), h, 15.0, 600, c.text);
    let mut t = a.cut_top(60.0);
    ui.text(&span(st.screen.total(day)), rect(t.x, t.y, t.w, 34.0), 28.0, 600, c.text);
    ui.text(&name, rect(t.x, t.y + 35.0, t.w, 18.0), 12.5, 400, c.dim);
    let days = a.cut_top(138.0);
    a.cut_top(GAP);
    ui.card(days);
    t = days.inset(12.0, 10.0);
    let first = day.week_start(st.cfg.general.week_starts_monday);
    let week: Vec<_> = (0..7).map(|i| first.add(i)).collect();
    let max = week.iter().map(|d| st.screen.total(*d)).max().unwrap_or(0).max(3600) as f32;
    for (d, r) in week.into_iter().zip(t.columns(7, 8.0)) {
        let v = st.screen.total(d) as f32 / max;
        let bar = rect(r.x + 4.0, r.y, r.w - 8.0, r.h - 24.0);
        ui.p.fill(bar, 8.0, c.well);
        let q = rect(bar.x, bar.bottom() - (bar.h * v).max(if v > 0.0 { 8.0 } else { 0.0 }), bar.w, (bar.h * v).max(8.0));
        if v > 0.0 {
            let k = if d == day { 1.0 } else { 0.42 };
            ui.p.fill_gradient(q, 8.0, &[(0.0, c.accent.mix(Color::WHITE, 0.2).alpha(k)), (1.0, c.accent.alpha(k * 0.8))], false);
        }
        ui.center(
            weekday_short(d.weekday()).trim_end_matches('.'),
            rect(r.x - 4.0, r.bottom() - 19.0, r.w + 8.0, 16.0),
            11.0,
            if d == day { 600 } else { 400 },
            if d == day { c.text } else { c.faint },
        );
        if d <= today {
            ui.spot(r, &format!("{}: {}", weekday(d.weekday()), span(st.screen.total(d))), 9.0, Act::ScreenDay(d.days() - today.days())).role = Role::Radio(d == day);
        }
    }
    let top = st.screen.top(day, 6);
    let inner = (a.h - SECTION).max(0.0);
    let apps = ui.section(&mut a, inner, Some(g::APPS), tr("Apps"), "");
    if top.is_empty() {
        ui.center(tr("Nothing recorded that day"), apps, 13.0, 400, c.faint);
    }
    let list: Vec<_> = top.into_iter().map(|(id, s)| (id, s as f32, span(s))).collect();
    programs(ui, apps, &list);
}

/// A preview represents the whole app. Never guess between two sessions or use the current player as a fallback.
fn preview_player<'a>(st: &'a State, id: &str) -> Option<&'a Player> {
    if !st.cfg.home.media || st.players.is_empty() {
        return None;
    }
    let windows = st.wins.iter().filter_map(|w| Some((st.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
    let mut matches = st.players.iter().filter(|p| smooth_core::tasks::media_owner(&p.app, windows.clone()) == Some(id));
    let p = matches.next()?;
    (matches.next().is_none() && (p.can_prev || p.can_play_pause || p.can_next)).then_some(p)
}

/// All windows of one app, as live pictures.
fn app_windows(ui: &mut Ui, id: &str) {
    let (st, c) = (ui.st, ui.c);
    let list = st.windows_on(id, ui.ctx.monitor);
    let mut area = ui.p.area();
    let player = preview_player(st, id);
    if let Some(p) = player {
        let keys = area.cut_bottom(KEYS).offset(0.0, -10.0);
        let cmd = |b| Cmd::Preview(p.key, b);
        let toggle = if p.playing { Button::Pause } else { Button::Play };
        super::home::transport_keys(ui, keys, p.playing, p.can_prev.then(|| cmd(Button::Previous)), p.can_play_pause.then(|| cmd(toggle)), p.can_next.then(|| cmd(Button::Next)));
    }
    let calls = st.discord_on(id, ui.ctx.monitor);
    if !calls.is_empty() {
        let keys = area.cut_bottom(KEYS).offset(0.0, -10.0);
        call_keys(ui, keys, st.discord.filter(|v| calls.contains(&v.window)));
    }
    let rows = list.len().div_ceil(4).max(1);
    let step = ((area.h - 20.0) / rows as f32).min(176.0);
    for (n, w) in list.iter().enumerate() {
        let r = rect(13.0 + (n % 4) as f32 * 236.0, 13.0 + (n / 4) as f32 * step, PREVIEW.0, step - 6.0);
        let on = w.hwnd == st.active;
        if on {
            ui.p.fill(r, 15.0, c.accent.alpha(0.18));
        }
        ui.spot(r, &w.title, 15.0, Act::Window(w.hwnd)).role = Role::Radio(on);
        preview(ui, w, r, true, player);
    }
}
/// Mute and deafen in Discord. As long as it does not say how they are, there is nothing to press.
fn call_keys(ui: &mut Ui, keys: Rect, voice: Option<Voice>) {
    let c = ui.c;
    let row = keys.center(112.0, 32.0).columns(2, 8.0);
    for (r, (action, glyph)) in row.into_iter().zip([(Action::Mute, g::MIC), (Action::Deafen, g::HEADPHONES)]) {
        let Some(v) = voice else {
            ui.p.fill(r, 16.0, c.card);
            ui.p.icon(glyph, r, 15.0, c.faint);
            continue;
        };
        let on = v.on(action);
        let col = if on { c.bad } else { c.text };
        ui.p.fill(r, 16.0, if on { c.bad.alpha(0.18) } else { c.track });
        ui.p.icon(glyph, r, 15.0, col);
        if on {
            ui.p.line((r.cx() - 7.5, r.cy() - 7.5), (r.cx() + 7.5, r.cy() + 7.5), 1.8, col);
        }
        let name = match (action, on) {
            (Action::Mute, false) => tr("Mute in Discord"),
            (Action::Mute, true) => tr("Unmute in Discord"),
            (Action::Deafen, false) => tr("Deafen in Discord"),
            (Action::Deafen, true) => tr("Undeafen in Discord"),
        };
        ui.spot(r, name, 16.0, Act::Discord(v.window, action, !on)).role = Role::Toggle(on);
    }
}
/// The name of a window and what it looks like now. `closes`: with a button for that.
fn preview(ui: &mut Ui, w: &Win, r: Rect, closes: bool, player: Option<&Player>) {
    let mut h = rect(r.x + 10.0, r.y + 4.0, r.w - 14.0, 28.0);
    let x = h.cut_right(26.0);
    if closes {
        ui.icon_button(x.center(24.0, 24.0), g::CLOSE, &format!("{} {}", tr("Close"), w.title), Act::CloseWindow(w.hwnd));
    }
    ui.text(&w.title, h, 12.0, 400, ui.c.text);
    let shot = rect(r.x + 8.0, r.y + 34.0, r.w - 16.0, r.h - 42.0);
    if shot.h <= 0.0 {
        return;
    }
    ui.p.fill(shot, 9.0, ui.c.card);
    if !w.minimized {
        ui.out.thumbs.push((w.hwnd, shot));
    } else if let Some(id) = ui.st.owner.get(&w.hwnd) {
        if let (Some(p), Some(t), Some(cover)) = (player, &ui.st.track, &ui.st.cover) {
            if shot.h > 24.0 && p.app.eq_ignore_ascii_case(&t.app) {
                let side = (shot.h - 16.0).min(104.0);
                let tint = music_color(ui.st);
                ui.p.fill_gradient(shot, 9.0, &[(0.0, tint.alpha(0.26)), (1.0, tint.alpha(0.08))], true);
                ui.p.image(&cover.1, shot.center(side, side), 10.0, 1.0);
                return;
            }
        }
        ui.picture(&IconRef::App(id.clone()), shot.center(40.0, 40.0));
    }
}

pub fn body(ui: &mut Ui, w: &What) {
    let st = ui.st;
    let mut a = ui.p.area();
    if *w == What::Widget(Island::Ai) {
        let all: Vec<_> = plans(st).cloned().collect();
        let now = utc(st);
        for (i, p) in all.iter().enumerate() {
            if i > 0 {
                a.cut_top(GAP);
            }
            plan(ui, a.cut_top(plan_height(p, now)), p);
        }
        return;
    }
    if *w != What::Widget(Island::Wallpaper) {
        return;
    }
    for row in st.wallpapers.chunks(3) {
        for (p, r) in row.iter().zip(a.cut_top(88.0).columns(3, 8.0)) {
            let r = rect(r.x, r.y, r.w, r.h - 8.0);
            match st.icon(&format!("wall:{p}")) {
                Some(b) => ui.p.image(&b, r, 12.0, 1.0),
                None => ui.p.fill(r, 12.0, ui.c.card),
            }
            let name = smooth_platform::util::file_stem(p);
            ui.spot(r, &name, 12.0, Act::Wallpaper(p.clone()));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn limits_fit_the_last_warning_and_scroll_only_at_the_screen_edge() {
        let mut st = example();
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let panel = What::Widget(Island::Ai);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + TITLE + 4.0 + 210.0);
        for i in 1..=5 {
            let w = Window { label: String::new(), used: 87.0, resets_at: utc(&st) + 4000, length: 7200 };
            st.accounts.push(Plan { id: i.to_string(), windows: vec![w], spare: 1, ..Default::default() });
            let cards = i as f32 * (26.0 + HEAD + LIMIT + 2.0 * LINE) + (i - 1) as f32 * GAP;
            assert_eq!(plans_height(&st), cards);
            assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + TITLE + 4.0 + cards);
        }
        assert_eq!(size(&st, Ctx { h: 520.0, ..ctx }, &panel).1, 430.0);
        st.cfg.ai.accounts.insert("5".into(), Seat::Hidden);
        assert_eq!(plans(&st).count(), 4);
        assert_eq!(size(&st, ctx, &panel).1, PAD * 2.0 + TITLE + 4.0 + plans_height(&st));
    }

    fn example() -> State {
        let mut st = State::new(Default::default(), smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.owner.insert(1, "Player".into());
        st.wins.push(Win { hwnd: 1, title: "Other.exe".into(), aumid: "Player.Id".into(), exe: r"C:\Apps\Player.exe".into(), pid: 1, minimized: false, monitor: 1 });
        for (key, app) in [(1, "Other.exe"), (2, "player.EXE")] {
            st.players.push(Player { key, title: String::new(), artist: String::new(), app: app.into(), playing: key == 1, can_play_pause: true, can_prev: false, can_next: false });
        }
        st
    }

    #[test]
    fn shared_executable_does_not_target_another_profile() {
        let mut st = example();
        st.owner.insert(2, "Work".into());
        st.wins.push(Win { hwnd: 2, aumid: "Work.Id".into(), ..st.wins[0].clone() });
        assert!(preview_player(&st, "Player").is_none());
        assert!(preview_player(&st, "Work").is_none());
        st.players[1].app = "Work.Id".into();
        assert!(preview_player(&st, "Player").is_none());
        assert_eq!(preview_player(&st, "Work").unwrap().key, 2);
    }

    #[test]
    fn preview_targets_the_owner_even_when_paused() {
        let mut st = example();
        assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        assert!(preview_player(&st, "Unrelated").is_none());
        for name in ["PLAYER.ID", "player", r"C:\Apps\Player.exe"] {
            st.players[1].app = name.into();
            assert_eq!(preview_player(&st, "Player").unwrap().key, 2);
        }
        st.players.pop();
        assert!(preview_player(&st, "Player").is_none());
    }

    #[test]
    fn preview_has_no_controls_for_ambiguous_disabled_or_read_only_sessions() {
        let mut st = example();
        st.players[0].app = "Player.exe".into();
        assert!(preview_player(&st, "Player").is_none());
        st.players.pop();
        st.cfg.home.media = false;
        assert!(preview_player(&st, "Player").is_none());
        st.cfg.home.media = true;
        st.players[0].can_play_pause = false;
        assert!(preview_player(&st, "Player").is_none());
        st.players[0].can_next = true;
        assert!(preview_player(&st, "Player").is_some());
    }

    #[test]
    fn preview_reserves_one_row_per_app_and_respects_screen_height() {
        let mut st = example();
        let mut ctx = Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 };
        let what = What::Windows("Player".into());
        let height = size(&st, ctx, &what).1;
        st.cfg.home.media = false;
        assert_eq!(height, size(&st, ctx, &what).1 + KEYS);
        st.cfg.home.media = true;
        ctx.h = 300.0;
        assert_eq!(size(&st, ctx, &what).1, 210.0);
    }

    /// What can be pressed in the preview of an app, as name and action.
    fn pressed(st: &State, id: &str) -> Vec<(String, Act)> {
        use windows::Win32::System::WinRT::*;
        let queue = DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA };
        let _queue = unsafe { CreateDispatcherQueueController(queue) }.unwrap();
        let gfx = smooth_compose::Gfx::new().unwrap();
        let (ctx, what) = (Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 }, What::Windows(id.into()));
        let (w, h) = size(st, ctx, &what);
        let mut spots = vec![];
        gfx.offscreen(w as u32, h as u32, 1.0, |p| {
            let mut ui = Ui::new(p, st, ctx);
            draw(&mut ui, &what);
            spots = ui.out.spots;
        })
        .unwrap();
        let below = spots.iter().find(|s| matches!(s.act, Act::Window(_))).unwrap().r.bottom();
        for s in spots.iter().filter(|s| matches!(s.act, Act::Discord(..))) {
            assert!(s.r.y >= below && s.r.bottom() <= h && s.r.x >= 0.0 && s.r.right() <= w, "{:?} is not below the window", s.r);
        }
        spots.into_iter().map(|s| (s.label, s.act)).collect()
    }

    #[test]
    fn discord_can_be_muted_below_its_window() {
        let mut st = example();
        st.owner.insert(3, "Discord".into());
        st.wins.push(Win { hwnd: 3, exe: r"C:\L\Discord\app-1.0.9275\Discord.exe".into(), aumid: "com.squirrel.Discord.Discord".into(), ..st.wins[0].clone() });
        let calls = |st: &State, id: &str| -> Vec<_> { pressed(st, id).into_iter().filter_map(|(name, a)| if let Act::Discord(w, a, on) = a { Some((name, w, a, on)) } else { None }).collect() };
        // Nothing is known yet: the place is kept, but there is nothing to press.
        assert_eq!(calls(&st, "Discord"), []);
        st.discord = Some(Voice { window: 3, muted: false, deafened: true });
        assert_eq!(calls(&st, "Discord"), [("Mute in Discord".into(), 3, Action::Mute, true), ("Undeafen in Discord".into(), 3, Action::Deafen, false)]);
        // Another app keeps what it had, and what is known of another window is not shown for this one.
        assert_eq!(calls(&st, "Player"), []);
        assert!(pressed(&st, "Player").iter().any(|s| matches!(s.1, Act::Media(Cmd::Preview(2, Button::Play)))));
        st.discord = Some(Voice { window: 4, muted: false, deafened: false });
        assert_eq!(calls(&st, "Discord"), []);
    }

    #[test]
    fn discord_keeps_the_controls_of_what_it_plays() {
        let mut st = example();
        st.wins[0].exe = r"C:\L\Discord.exe".into();
        let (ctx, what) = (Ctx { w: 1366.0, h: 768.0, monitor: 1, apps: 1 }, What::Windows("Player".into()));
        st.players[1].app = "Player.Id".into();
        st.discord = Some(Voice { window: 1, muted: true, deafened: false });
        let names: Vec<_> = pressed(&st, "Player").into_iter().map(|s| s.0).collect();
        assert!(["Play", "Unmute in Discord", "Deafen in Discord"].iter().all(|n| names.iter().any(|x| x == n)), "{names:?}");
        let both = size(&st, ctx, &what).1;
        st.players.clear();
        assert_eq!(size(&st, ctx, &what).1, both - KEYS);
        st.discord = None;
        assert_eq!(size(&st, ctx, &what).1, both - KEYS, "it does not grow once the switches are found");
        st.wins[0].exe = "msedge.exe".into();
        assert_eq!(size(&st, ctx, &what).1, both - 2.0 * KEYS);
    }
}
