//! The bar: the islands and the pill at rest.
use crate::state::*;
use crate::ui::*;
use smooth_compose::painter::{Painter, Shared};
use smooth_compose::Align;
use smooth_core::agents::Phase;
use smooth_core::bubble::Level;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Ai, Amount, Count, Detail, DiskShows, Island};
use smooth_core::date::{countdown, minutes, Date};
use smooth_core::feeds::Sky;
use smooth_core::i18n::{plural, span, tr, weekday_short};
use smooth_core::{rect, Rect};

pub const H: f32 = 40.0;
pub const PILL_H: f32 = 46.0;
pub const SLOT: f32 = 42.0;
pub fn bar_h(st: &State) -> f32 {
    if st.cfg.bar.dynamic_island {
        match st.cfg.bar.size {
            Amount::Small => 42.0,
            Amount::Normal => 48.0,
            Amount::Large => 56.0,
        }
    } else {
        H
    }
}
pub fn slot_w(st: &State) -> f32 {
    if st.cfg.bar.dynamic_island {
        bar_h(st)
    } else {
        SLOT
    }
}
/// What is on the bar grows and shrinks with it.
fn grade(st: &State) -> f32 {
    if st.cfg.bar.dynamic_island {
        bar_h(st) / 48.0
    } else {
        1.0
    }
}
fn icon_sz(st: &State) -> f32 {
    if st.cfg.bar.dynamic_island {
        ((st.cfg.bar.icon_size + 4.0).clamp(20.0, 34.0) * grade(st)).round()
    } else {
        st.cfg.bar.icon_size
    }
}
/// The sprite of the mark, among those of the apps.
const START: &str = "start:";
/// The picture of a screenshot in the pill.
const SHOT_H: f32 = 34.0;
const SHOT_GAP: f32 = 6.0;
pub const SHOT_ROUND: f32 = 10.0;
pub const CODE_SIZE: (f32, f32) = (400.0, 196.0);

/// Lays things out from left to right. Without a painter it only measures.
struct Flow<'u, 'a, 'p> {
    ui: Option<&'u mut Ui<'a, 'p>>,
    sh: &'u Shared,
    c: Palette,
    x: f32,
    h: f32,
}
impl<'a, 'p> Flow<'_, 'a, 'p> {
    fn add(&mut self, w: f32, f: impl FnOnce(&mut Ui<'a, 'p>, Rect)) {
        let r = rect(self.x, 0.0, w, self.h);
        if let Some(ui) = &mut self.ui {
            f(ui, r);
        }
        self.x += w;
    }
    fn gap(&mut self, w: f32) {
        self.x += w;
    }
    fn text(&mut self, s: &str, size: f32, weight: u16, col: Color) {
        self.sized(s, s, size, weight, col);
    }
    /// Text in the space `like` would take, so that the island does not twitch with every digit.
    fn sized(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.text(s, r, size, weight, col));
    }
    /// The same in the middle of that space, for what stands alone: one digit less leaves the same
    /// on both sides.
    fn middle(&mut self, s: &str, like: &str, size: f32, weight: u16, col: Color) {
        let w = self.sh.measure(s, size, weight, None).0.max(self.sh.measure(like, size, weight, None).0).ceil() + 1.0;
        self.add(w, |ui, r| ui.center(s, r, size, weight, col));
    }
    fn icon(&mut self, glyph: char, size: f32, col: Color) {
        self.add(size + 2.0, |ui, r| ui.p.icon(glyph, r, size, col));
    }
}

pub fn size(st: &State, sh: &Shared, ctx: Ctx, i: Island) -> (f32, f32) {
    let h = if i == Island::Pill { pill_height(st, ctx.monitor) } else { bar_h(st) };
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    island(&mut f, st, ctx, i);
    (f.x.ceil(), h)
}
/// The Dynamic Island in a mode of its own choosing, whatever it shows right now.
pub fn pill_size(st: &State, sh: &Shared, ctx: Ctx, mode: IslandMode, room: Option<f32>) -> (f32, f32) {
    let h = island_height(st, mode);
    let mut f = Flow { ui: None, sh, c: st.pal, x: 0.0, h };
    pill_in(&mut f, st, ctx.monitor, mode, room);
    (f.x.ceil(), h)
}
/// How much wider and higher the Dynamic Island is than usual.
fn roomy(st: &State) -> (f32, f32) {
    match st.cfg.bar.island_size {
        Amount::Small => (0.55, 0.88),
        Amount::Normal => (1.0, 1.0),
        Amount::Large => (1.35, 1.14),
    }
}
fn island_height(st: &State, mode: IslandMode) -> f32 {
    match mode {
        IslandMode::Tucked => 10.0,
        IslandMode::Compact => 30.0,
        IslandMode::Rest => (42.0 * roomy(st).1).round(),
        IslandMode::Full => match st.pill() {
            Pill::Media => music_height(st) + others_height(st),
            Pill::Toast => 72.0,
            Pill::Code => 64.0,
            _ => 50.0,
        },
    }
}
pub fn pill_height(st: &State, monitor: isize) -> f32 {
    if st.cfg.bar.dynamic_island {
        return island_height(st, st.island_visual(monitor));
    }
    match st.pill() {
        Pill::Toast => 62.0,
        _ => PILL_H,
    }
}
pub fn draw(ui: &mut Ui, i: Island) {
    let (st, ctx, c, h) = (ui.st, ui.ctx, ui.c, ui.p.area().h);
    let sh = ui.p.shared();
    if let Some(whole) = whole(st, i) {
        let a = ui.p.area();
        let s = ui.spot(a, &whole.0, a.h / 2.0, whole.1);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail(st, i);
        s.take = st.shot.map(|s| s.id).filter(|_| i == Island::Pill && st.pill() == Pill::Shot);
        // Without words on it, it says them when pointed at.
        s.tip = match i {
            Island::Ai if st.cfg.ai.detail == Detail::Rings => Some(s.detail.clone()),
            Island::ShowDesktop => Some(s.label.clone()),
            _ => None,
        };
    }
    if i == Island::Pill {
        song_light(ui);
    }
    island(&mut Flow { ui: Some(ui), sh, c, x: 0.0, h }, st, ctx, i);
}

/// A song lights the Dynamic Island in the colour of its cover, from the side where that is.
fn song_light(ui: &Ui) {
    let st = ui.st;
    let mode = st.island_visual(ui.ctx.monitor);
    let playing = st.track.as_ref().is_some_and(|t| t.playing);
    if !st.cfg.bar.dynamic_island || !playing || mode == IslandMode::Tucked || st.pill() != Pill::Media {
        return;
    }
    let (a, col) = (ui.p.area(), on_black(music_color(st)));
    let round = super::radius(&What::Island(Island::Pill), a.h);
    let much = if mode == IslandMode::Full { 0.30 } else { 0.38 };
    let r = rect(a.x, a.y, (a.w * 0.72).max(a.h), a.h);
    ui.p.fill_gradient(r, round, &[(0.0, col.alpha(much)), (0.45, col.alpha(much * 0.34)), (1.0, col.alpha(0.0))], true);
}

/// What an island says, in words.
fn detail(st: &State, i: Island) -> String {
    let s = &st.stats;
    match i {
        Island::Memory if s.mem_total > 0 => format!("{}, {}", percent(s.mem_used as f32 / s.mem_total as f32), bytes(s.mem_used)),
        Island::Cpu => percent(s.cpu),
        Island::Gpu => s.gpu.map_or(String::new(), percent),
        Island::Disk => s.disks.first().map_or(String::new(), |d| match st.cfg.bar.disk {
            DiskShows::Free => tr("{} free").replace("{}", &bytes(disk_totals(st).0)),
            DiskShows::Activity => format!("{}: {}", d.letter, tr("{} active").replace("{}", &percent(d.busy))),
        }),
        Island::Network => format!("{} {}, {} {}", tr("Download"), speed(s.down), tr("Upload"), speed(s.up)),
        Island::Ai => {
            let all: Vec<_> = on_bar(st).map(|(p, w)| format!("{} {}", p.name, percent(st.cfg.ai.shown(w.used / 100.0)))).collect();
            let what = if st.cfg.ai.count == Count::Left && !all.is_empty() { format!("{} ", tr("Left:")) } else { String::new() };
            what + &all.join(", ")
        }
        Island::ScreenTime => span(st.screen.total(Date::of(st.now))),
        _ => String::new(),
    }
}

/// Islands that are one big button: what they are called and what they open.
fn whole(st: &State, i: Island) -> Option<(String, Act)> {
    let w = |s: &'static str| Some((tr(s).to_string(), Act::Toggle(What::Widget(i))));
    match i {
        Island::Pill => Some(match st.pill() {
            Pill::Toast => {
                let t = st.toast.as_ref()?;
                (
                    format!("{}: {}. {}", t.note.app, t.note.title, t.note.body),
                    match &t.to {
                        To::Sender => Act::NoteOpen(t.note.id),
                        To::Thread(id) => Act::Agent(id.clone()),
                        To::Update => Act::Open(What::Update),
                    },
                )
            }
            Pill::Agents => match st.busy_agents()[..] {
                [a] => (format!("{}: {}", a.title, doing(a.phase)), Act::Agent(a.id.clone())),
                _ => ("T3 Code".into(), st.t3().map_or(Act::Toggle(What::Home), |a| Act::App(a.id.clone()))),
            },
            Pill::Shot => (tr("Screenshot").into(), Act::Open(What::Shot)),
            Pill::Code => (format!("{}: {}", tr("Copy"), st.code.as_ref()?.digits), Act::CopyCode),
            Pill::Media => (st.track.as_ref().map(|t| format!("{} – {}", t.title, t.artist))?, Act::Toggle(What::Home)),
            _ => (tr("Home").to_string(), Act::Toggle(What::Home)),
        }),
        Island::Memory => w("Memory"),
        Island::Cpu => w("Processor"),
        Island::Gpu => w("Graphics card"),
        Island::Disk => w("Disks"),
        Island::Network => w("Network"),
        Island::Ai => w("AI limits"),
        Island::Github => w("GitHub"),
        Island::ScreenTime => w("Screen time"),
        Island::Wallpaper => w("Wallpaper"),
        Island::ShowDesktop => Some((super::settings::island_name(i).into(), Act::ShowDesktop)),
        Island::Status | Island::Apps | Island::Tray | Island::System => None,
    }
}

/// The AI accounts on the bar, each with the limit that stands for it.
fn on_bar(st: &State) -> impl Iterator<Item = (&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let seats = smooth_core::usage::seats(&st.cfg.ai, &st.accounts);
    st.accounts.iter().zip(seats).filter(|x| x.1 == smooth_core::config::Seat::Bar).filter_map(|(p, _)| Some((p, p.main(st.cfg.ai.number, utc(st))?)))
}

pub fn percent(v: f32) -> String {
    smooth_core::i18n::percent((v.clamp(0.0, 1.0) * 100.0).round() as u32)
}
pub fn disk_totals(st: &State) -> (u64, u64) {
    st.stats.disks.iter().fold((0u64, 0u64), |(f, t), d| (f.saturating_add(d.free), t.saturating_add(d.total)))
}
pub fn disk_color(c: &Palette, free: u64, total: u64) -> Color {
    if total == 0 {
        return c.accent;
    }
    const GB: u64 = 1_000_000_000;
    let used = 1.0 - free as f32 / total as f32;
    if (used > 0.95 && free < 20 * GB) || (used > 0.90 && free < 10 * GB) {
        c.bad
    } else if (used > 0.90 && free < 40 * GB) || (used > 0.85 && free < 25 * GB) {
        c.warn
    } else {
        c.accent
    }
}
pub fn load_color(c: &Palette, v: f32) -> Color {
    if v > 0.92 {
        c.bad
    } else if v > 0.8 {
        c.warn
    } else {
        c.accent
    }
}
/// The empty part next to it. That is all there is to see of a limit with nothing left, so it has to say so.
pub fn load_track(c: &Palette, v: f32) -> Color {
    if v > 0.8 {
        load_color(c, v).alpha(0.3)
    } else {
        c.track
    }
}
/// How far a limit is used, in words.
pub fn limit(ai: &Ai, used: f32) -> String {
    let p = percent(ai.shown(used / 100.0));
    match ai.count {
        Count::Left => tr("{} left").replace("{}", &p),
        Count::Used => p,
    }
}
pub fn speed(v: f64) -> String {
    format!("{}{}", bytes(v as u64), tr("/s"))
}

fn gauge(f: &mut Flow, v: f32, glyph: char, di: bool, z: f32) {
    let col = load_color(&f.c, v);
    gauge_colored(f, v, glyph, di, z, col);
}
fn gauge_colored(f: &mut Flow, v: f32, glyph: char, di: bool, z: f32, col: Color) {
    let c = f.c;
    let rad = if di { 12.5 * z } else { 11.0 };
    f.add(if di { 28.0 * z } else { 24.0 }, |ui, r| {
        ui.p.ring(r.cx(), r.cy(), rad, if di { 2.7 * z } else { 2.4 }, v, col, c.track);
        sign(ui.p, glyph, r, if di { 11.5 * z } else { 10.0 }, c.dim);
    });
}
/// An icon of the font, or the graphics card, which the font does not have: a board with two
/// fans, the same on both sides so that it sits in the middle of its ring.
pub fn sign(p: &Painter, glyph: char, r: Rect, size: f32, col: Color) {
    if glyph != g::GPU {
        return p.icon(glyph, r, size, col);
    }
    let line = size * 0.095;
    let b = r.center(size * 1.16, size * 0.70);
    p.stroke(b, size * 0.16, line, col);
    for side in [-1.0, 1.0] {
        p.ring(b.cx() + side * size * 0.255, b.cy(), size * 0.155, line, 1.0, col, col);
    }
}

pub fn sky_glyph(s: Sky, day: bool) -> &'static str {
    match s {
        Sky::Clear if day => "☀️",
        Sky::Clear => "🌙",
        Sky::Partly if day => "⛅",
        Sky::Partly | Sky::Cloudy => "☁️",
        Sky::Fog => "🌫️",
        Sky::Rain => "🌧️",
        Sky::Snow => "🌨️",
        Sky::Storm => "⛈️",
    }
}
pub fn degrees(st: &State, t: f32) -> String {
    let t = if st.cfg.weather.units == smooth_core::config::Units::Fahrenheit { t * 1.8 + 32.0 } else { t };
    format!("{}°", t.round() as i32)
}
pub fn net_glyph(st: &State) -> char {
    let n = &st.net;
    if n.name.is_empty() {
        g::OFFLINE
    } else if n.wireless {
        g::WIFI[n.bars.min(4) as usize]
    } else {
        g::ETHERNET
    }
}
pub fn volume_glyph(st: &State) -> char {
    let s = &st.sound;
    match (s.volume * 100.0) as u32 {
        _ if s.muted => g::MUTE,
        0 => g::VOLUME[0],
        1..=33 => g::VOLUME[1],
        34..=66 => g::VOLUME[2],
        _ => g::VOLUME[3],
    }
}
pub fn battery_glyph(b: &smooth_platform::power::Battery) -> char {
    let i = (b.percent as usize + 5) / 10;
    if b.plugged {
        g::CHARGING[i.min(10)]
    } else {
        g::BATTERY[i.min(10)]
    }
}

fn pinned_tray(st: &State) -> impl Iterator<Item = usize> + '_ {
    st.cfg.bar.tray_pins.iter().filter_map(|key| st.tray.iter().position(|t| t.available() && t.pin_key == *key))
}

fn tray(f: &mut Flow, st: &State, ctx: Ctx) {
    let pins: Vec<_> = pinned_tray(st).collect();
    if pins.is_empty() {
        return;
    }
    let slots = ((ctx.w * 0.18 / 32.0) as usize).max(2);
    let visible = if pins.len() > slots { slots - 1 } else { pins.len() };
    f.gap(5.0);
    for &i in &pins[..visible] {
        f.add(32.0, |ui, r| super::quick::tray_icon(ui, i, r.center(32.0, 32.0)));
    }
    if visible < pins.len() {
        f.add(36.0, |ui, r| {
            let q = r.center(36.0, 32.0);
            ui.center(&format!("+{}", pins.len() - visible), q, 12.0, 600, ui.c.dim);
            ui.spot(q, tr("In the background"), 11.0, Act::Open(What::Quick(Quick::Main)));
        });
    }
    f.gap(5.0);
}

/// One of several buttons on the same island.
fn chunk<'u, 'a, 'p>(f: &mut Flow<'u, 'a, 'p>, st: &State, label: &str, detail: String, act: Act, draw: &mut dyn FnMut(&mut Flow<'u, 'a, 'p>)) {
    let (from, line) = (f.x, f.c.line);
    f.gap(9.0);
    draw(f);
    f.gap(9.0);
    let r = rect(from, 4.0, f.x - from, f.h - 8.0);
    if let Some(ui) = &mut f.ui {
        if st.cfg.bar.dynamic_island && from > 6.0 {
            ui.p.fill(rect(from, r.cy() - 7.0, 1.0, 14.0), 0.5, line);
        }
        let s = ui.spot(r, label, 16.0, act);
        s.alt = Act::Open(What::Menu(Menu::Bar));
        s.detail = detail;
    }
}

fn island(f: &mut Flow, st: &State, ctx: Ctx, i: Island) {
    let c = f.c;
    let day = Date::of(st.now);
    match i {
        Island::Pill => return pill(f, st, ctx.monitor),
        Island::Apps => return apps(f, st, ctx),
        Island::Tray => return tray(f, st, ctx),
        Island::ShowDesktop => return f.add(H, |ui, r| ui.p.icon(g::SCREEN, r, 18.0, c.text)),
        Island::Status => {
            let di = st.cfg.bar.dynamic_island;
            let k = grade(st);
            f.gap(6.0);
            // First of all, because somebody wants something.
            let n = st.notes.len();
            if di && n > 0 {
                chunk(f, st, tr("Notifications"), n.to_string(), Act::Notes, &mut |f| {
                    f.icon(g::BELL, 15.0 * k, c.accent);
                    f.gap(5.0 * k);
                    f.sized(&n.min(99).to_string(), "8", 13.0 * k, 600, c.text);
                });
            }
            if let Some(w) = &st.weather {
                chunk(f, st, tr("Weather"), degrees(st, w.temp), Act::Toggle(What::Weather), &mut |f| {
                    f.text(sky_glyph(w.sky, w.day), 14.0 * k, 400, c.text);
                    f.gap(5.0);
                    f.text(&degrees(st, w.temp), 13.0 * k, 600, c.text);
                });
            }
            // Whoever is in a call reaches for it in a hurry, so it is a button of its own.
            let quiet = st.sound.mic == Some(true);
            if quiet || !st.in_use.microphone.is_empty() {
                let act = if st.sound.mic.is_some() { Act::Mic(!quiet) } else { Act::Toggle(What::Quick(Quick::Main)) };
                let app = st.in_use.microphone.first().map_or(String::new(), |m| tr("{} is listening").replace("{}", &st.app_name(m)));
                chunk(f, st, if quiet { tr("Unmute microphone") } else { tr("Mute microphone") }, app, act, &mut |f| {
                    f.icon(if quiet { g::MIC_OFF } else { g::MIC }, 14.0, if quiet { c.bad } else { c.warn })
                });
            }
            let now = format!("{}, {}", if st.net.name.is_empty() { tr("Not connected") } else { &st.net.name }, percent(st.sound.volume));
            chunk(f, st, tr("Quick settings"), now, Act::Toggle(What::Quick(Quick::Main)), &mut |f| {
                if !st.in_use.camera.is_empty() {
                    f.icon(g::CAMERA, 13.0 * k, c.good);
                    f.gap(7.0 * k);
                }
                f.icon(net_glyph(st), 15.0 * k, if st.net.online { c.text } else { c.dim });
                f.gap(8.0 * k);
                f.icon(volume_glyph(st), 15.0 * k, if st.sound.muted { c.dim } else { c.text });
                if let Some(b) = st.battery.as_ref().filter(|b| !(di && st.cfg.bar.tidy && b.plugged && b.percent >= 95)) {
                    f.gap(8.0 * k);
                    f.icon(battery_glyph(b), 17.0 * k, if b.percent <= 10 && !b.plugged { c.bad } else { c.text });
                    f.gap(3.0);
                    f.sized(&smooth_core::i18n::percent(b.percent), "88%", 12.5 * k, 400, c.dim);
                }
            });
            let now = smooth_core::i18n::long_date(day) + ", " + &st.bar_clock();
            chunk(f, st, tr("Home"), now, Act::Toggle(What::Home), &mut |f| {
                f.text(&format!("{} {}", weekday_short(day.weekday()), day.d), if di { 14.0 * k } else { 13.0 }, 400, c.dim);
                f.gap(7.0);
                f.sized(&st.bar_clock(), &st.bar_clock_sample(), if di { 15.0 * k } else { 13.5 }, 600, c.text);
            });
            f.gap(6.0);
            return;
        }
        Island::System => {
            let (s, di, z) = (&st.stats, st.cfg.bar.dynamic_island, grade(st));
            let size = if di { 14.5 * z } else { 13.0 };
            let mem = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            f.gap(5.0);
            let all = [(Island::Cpu, tr("Processor"), Some(s.cpu), g::CPU), (Island::Gpu, tr("Graphics card"), s.gpu, g::GPU), (Island::Memory, tr("Memory"), Some(mem), g::MEMORY)];
            for (i, name, v, glyph) in all {
                let Some(v) = v else { continue };
                chunk(f, st, name, detail(st, i), Act::Toggle(What::Widget(i)), &mut |f| {
                    gauge(f, v, glyph, di, z);
                    f.gap(6.0 * z);
                    f.middle(&percent(v), "88%", size, 600, c.text);
                });
            }
            let (free, total) = disk_totals(st);
            let col = disk_color(&c, free, total);
            if total > 0 && (!st.cfg.bar.tidy || col != c.accent) {
                chunk(f, st, tr("Disks"), detail(st, Island::Disk), Act::Toggle(What::Widget(Island::Disk)), &mut |f| {
                    gauge_colored(f, 1.0 - free as f32 / total as f32, g::DISK, di, z, col);
                    f.gap(7.0 * z);
                    f.text(&bytes(free), size, 600, c.text);
                });
            }
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    let di = st.cfg.bar.dynamic_island;
    let z = grade(st);
    f.gap(10.0);
    match i {
        Island::Memory => {
            let s = &st.stats;
            let v = if s.mem_total > 0 { s.mem_used as f32 / s.mem_total as f32 } else { 0.0 };
            gauge(f, v, g::MEMORY, di, z);
            f.gap(8.0);
            f.sized(&percent(v), "88%", if di { 14.5 * z } else { 13.0 }, 600, c.text);
            f.gap(6.0);
            f.sized(&bytes(s.mem_used), &bytes(s.mem_total), if di { 13.5 * z } else { 12.5 }, 400, c.dim);
        }
        Island::Cpu | Island::Gpu => {
            let (v, past, glyph) = if i == Island::Cpu { (st.stats.cpu, &st.cpu, g::CPU) } else { (st.stats.gpu.unwrap_or(0.0), &st.gpu, g::GPU) };
            let size = if di { 16.5 * z } else { 15.0 };
            f.add(size + 2.0, |ui, r| sign(ui.p, glyph, r, size, c.dim));
            f.gap(7.0);
            f.sized(&percent(v), "88%", if di { 14.5 * z } else { 13.0 }, 600, c.text);
            f.gap(8.0);
            f.add(if di { 58.0 * z } else { 52.0 }, |ui, r| {
                let mut h: Vec<f32> = past.iter().copied().collect();
                while h.len() < 30 {
                    h.insert(0, 0.0);
                }
                ui.p.chart(rect(r.x, if di { 11.0 * z } else { 11.0 }, r.w, r.h - if di { 22.0 * z } else { 22.0 }), &h[h.len() - 30..], 1.8, load_color(&c, v), true);
            });
        }
        Island::Disk => match st.cfg.bar.disk {
            DiskShows::Free => {
                let (free, total) = disk_totals(st);
                let v = if total > 0 { 1.0 - free as f32 / total as f32 } else { 0.0 };
                gauge_colored(f, v, g::DISK, di, z, disk_color(&c, free, total));
                f.gap(8.0);
                f.text(&bytes(free), if di { 14.5 * z } else { 13.0 }, 600, c.text);
                f.gap(5.0);
                f.text(tr("free"), if di { 13.5 * z } else { 12.5 }, 400, c.dim);
            }
            DiskShows::Activity => {
                let d = st.stats.disks.first().cloned().unwrap_or_default();
                gauge(f, d.busy, g::DISK, di, z);
                f.gap(8.0);
                f.sized(&percent(d.busy), "88%", if di { 14.5 * z } else { 13.0 }, 600, c.text);
            }
        },
        Island::Network => {
            for (glyph, v) in [('↓', st.stats.down), ('↑', st.stats.up)] {
                f.text(&glyph.to_string(), 13.0, 600, c.accent);
                f.gap(4.0);
                f.sized(&speed(v), "88.8 MB/s", 12.5, 400, c.text);
                f.gap(if glyph == '↓' { 8.0 } else { 0.0 });
            }
        }
        Island::Ai => {
            let mut any = false;
            let cfg = &st.cfg.ai;
            if cfg.detail == Detail::Rings && on_bar(st).next().is_some() {
                // One small thing, quiet until a limit is nearly used up. The rest is a click away.
                let k = z;
                f.x = (f.h - 24.0 * k) / 2.0;
                f.add(24.0 * k, |ui, r| {
                    for (i, (_, w)) in on_bar(st).take(3).enumerate() {
                        let v = w.used / 100.0;
                        ui.p.ring(r.cx(), r.cy(), (10.6 - 3.7 * i as f32) * k, 2.3 * k, cfg.shown(v), if v > 0.8 { load_color(&c, v) } else { c.dim }, load_track(&c, v));
                    }
                });
                f.x += (f.h - 24.0 * k) / 2.0;
                return;
            }
            for (p, w) in on_bar(st) {
                let v = w.used / 100.0;
                let shown = cfg.shown(v);
                f.gap(if any { 12.0 } else { 0.0 });
                any = true;
                f.add(23.0, |ui, r| limit_ring(ui, st, p, r, (10.0, 2.4), (shown, load_color(&c, v), load_track(&c, v))));
                f.gap(7.0);
                if cfg.detail == Detail::Names {
                    f.text(&p.name, 12.5, 400, c.dim);
                    f.gap(5.0);
                }
                f.sized(&percent(shown), "88%", 13.0, 600, c.text);
            }
            if !any {
                f.icon(g::BOLT, 14.0, c.dim);
                f.gap(7.0);
                f.text(tr("AI limits"), 12.5, 400, c.dim);
            }
        }
        Island::Github => {
            let today = st.github.iter().find(|d| d.0 == day).map_or(0, |d| d.2);
            f.icon(g::CODE, 14.0, c.dim);
            f.gap(8.0);
            f.text(&today.to_string(), 13.0, 600, c.text);
            f.gap(5.0);
            f.text(tr("today"), 12.5, 400, c.dim);
            f.gap(9.0);
            for i in (0..7).rev() {
                let level = st.github.iter().find(|d| d.0 == day.add(-i)).map_or(0, |d| d.1);
                f.add(10.0, |ui, r| ui.p.fill(r.center(10.0, 10.0), 3.0, level_color(&c, level)));
                f.gap(if i > 0 { 3.0 } else { 0.0 });
            }
        }
        Island::ScreenTime => {
            for (id, _) in st.screen.top(day, 3) {
                f.add(20.0, |ui, r| ui.picture(&IconRef::App(id), r.center(20.0, 20.0)));
                f.gap(3.0);
            }
            f.gap(5.0);
            f.text(&span(st.screen.total(day)), 13.0, 600, c.text);
        }
        Island::Wallpaper => {
            f.x = 5.0;
            f.add(74.0, |ui, r| {
                let r = r.inset(0.0, 5.0);
                match &st.wallpaper {
                    Some(b) => ui.p.image(b, r, r.h / 2.0, 1.0),
                    None => ui.p.fill(r, r.h / 2.0, c.track),
                }
            });
            f.gap(5.0);
            return;
        }
        _ => {}
    }
    f.gap(14.0);
}

/// Seconds since 1970 in UTC; the state keeps local time.
pub fn utc(_: &State) -> i64 {
    smooth_platform::util::now()
}
pub fn level_color(c: &Palette, level: u8) -> Color {
    match level {
        0 => c.track,
        n => c.accent.alpha([0.35, 0.55, 0.78, 1.0][(n as usize - 1).min(3)]),
    }
}

fn apps(f: &mut Flow, st: &State, ctx: Ctx) {
    let c = f.c;
    let slot = slot_w(st);
    let icon_size = icon_sz(st);
    // Side by side without a gap, so that the icons do not sink in between.
    let spot_sz = if st.cfg.bar.dynamic_island { (slot, bar_h(st) - 8.0) } else { (38.0, 34.0) };
    f.gap(if st.cfg.bar.dynamic_island { 8.0 } else { 5.0 });
    f.add(slot, |ui, r| {
        let a = r.center(spot_sz.0, spot_sz.1);
        ui.out.sprites.push(Sprite { key: START.into(), r: a.center(icon_size, icon_size), draw: Drawn::Mark, magnify: true });
        let s = ui.spot(a, tr("Start"), 11.0, Act::Toggle(What::Start));
        s.alt = Act::Open(What::Menu(Menu::Power));
        s.pic = Some(START.into());
    });
    let tasks = st.tasks_on(ctx.monitor);
    let n = tasks.len().min(ctx.apps);
    for t in &tasks[..n] {
        f.add(slot, |ui, r| {
            let name = st.app_name(&t.id);
            let on = t.windows.contains(&st.active);
            let alert = st.alert(t);
            let open = if t.windows.is_empty() { String::new() } else { format!(", {}", plural(t.windows.len() as u64, "window", "windows")) };
            let s = ui.spot(r.center(spot_sz.0, spot_sz.1), &format!("{name}{open}"), 11.0, Act::App(t.id.clone()));
            s.alt = Act::Open(What::Menu(Menu::App(t.id.clone())));
            s.tip = Some(name.clone());
            s.drag = Some(t.id.clone());
            s.pic = s.drag.clone();
            let icon = rect(r.cx() - icon_size / 2.0, r.cy() - icon_size / 2.0 - 2.0, icon_size, icon_size);
            let key = st.cfg.bar.icons.get(&t.id).unwrap_or(&t.id);
            let draw = match ui.st.icon(key) {
                Some(b) => Drawn::Icon(b, 1.0),
                None => Drawn::Letter(name),
            };
            ui.out.sprites.push(Sprite { key: t.id.clone(), r: icon, draw, magnify: true });
            if !t.windows.is_empty() {
                // A single, low-contrast selection glides behind the active app.
                if on {
                    let tint = c.accent.alpha(if c.dark { 0.15 } else { 0.10 });
                    let side = r.h - 8.0;
                    ui.out.sprites.push(Sprite { key: "active:".into(), r: r.center(side, side), draw: Drawn::Dot(tint), magnify: false });
                }
                let w = if on {
                    if st.cfg.bar.dynamic_island {
                        16.0
                    } else {
                        14.0
                    }
                } else if t.windows.len() > 1 {
                    8.0
                } else {
                    4.0
                };
                let col = if alert {
                    c.warn
                } else if on {
                    c.accent
                } else {
                    c.faint
                };
                ui.out.sprites.push(Sprite { key: format!("dot:{}", t.id), r: rect(r.cx() - w / 2.0, r.bottom() - 6.0, w, 3.0), draw: Drawn::Dot(col), magnify: false });
            }
        });
    }
    if n < tasks.len() {
        f.add(slot, |ui, r| {
            let alert = tasks[n..].iter().any(|t| st.alert(t));
            ui.p.icon(g::MORE, r, 16.0, if alert { c.warn } else { c.dim });
            ui.spot(r.center(spot_sz.0, spot_sz.1), tr("More apps"), 11.0, Act::Toggle(What::Widget(Island::Apps)));
        });
    }
    f.gap(if st.cfg.bar.dynamic_island { 8.0 } else { 5.0 });
}

/// What an agent is up to.
pub fn doing(p: Phase) -> &'static str {
    match p {
        Phase::Question => tr("Waiting for your answer"),
        Phase::Approval => tr("Waiting for your permission"),
        Phase::Failed => tr("Stopped by an error"),
        Phase::Done => tr("Finished"),
        Phase::Working | Phase::Idle => tr("At work"),
    }
}
pub fn greeting(st: &State) -> String {
    let hello = match minutes(st.now) / 60 {
        5..=11 => tr("Good morning"),
        12..=17 => tr("Good afternoon"),
        18..=22 => tr("Good evening"),
        _ => tr("Good night"),
    };
    let name = if st.cfg.general.name.is_empty() { st.user.split(' ').next().unwrap_or("") } else { &st.cfg.general.name };
    if name.is_empty() {
        hello.into()
    } else {
        format!("{hello}, {name}")
    }
}
/// The colour of the album cover, if that is wanted and there is one.
pub fn music_color(st: &State) -> Color {
    st.cover.as_ref().and_then(|c| c.2).filter(|_| st.cfg.look.album_colour).unwrap_or(st.pal.accent)
}

/// Where the picture of a screenshot sits in the pill.
pub fn shot_place(st: &State, monitor: isize) -> Option<Rect> {
    let p = st.stash.get(st.shot?.id)?.picture?;
    let w = (SHOT_H * p.w as f32 / p.h.max(1) as f32).clamp(SHOT_H, 64.0).round();
    Some(rect(SHOT_GAP, (pill_height(st, monitor) - SHOT_H) / 2.0, w, SHOT_H))
}

/// Preserve the album hue even when a dark cover or a light system theme
/// would make the accent disappear on the black capsule.
fn on_black(c: Color) -> Color {
    if c.contrast(Color::BLACK) >= 4.5 {
        c
    } else {
        c.mix(Color::WHITE, 0.48)
    }
}

/// High-contrast OLED palette for the Dynamic Island capsule regardless of light/dark theme.
fn di_palette(c: Palette) -> Palette {
    Palette {
        accent: on_black(c.accent),
        text: Color { r: 0.973, g: 0.980, b: 0.988, a: 1.0 },
        dim: Color { r: 0.886, g: 0.910, b: 0.941, a: 0.72 },
        faint: Color { r: 0.886, g: 0.910, b: 0.941, a: 0.48 },
        track: Color { r: 1.0, g: 1.0, b: 1.0, a: 0.16 },
        good: Color { r: 0.188, g: 0.820, b: 0.345, a: 1.0 },
        warn: Color { r: 1.0, g: 0.624, b: 0.039, a: 1.0 },
        ..c
    }
}

/// The two privacy lights keep their order and colour throughout a transition.
fn privacy(ui: &Ui, st: &State, right: f32, y: f32, radius: f32) {
    let mut x = right;
    for (apps, color) in [(&st.in_use.camera, ui.c.good), (&st.in_use.microphone, ui.c.warn)] {
        if !apps.is_empty() {
            ui.p.circle(x, y, radius * 1.85, color.alpha(0.17));
            ui.p.circle(x, y, radius, color);
            x -= radius * 4.5;
        }
    }
}

fn tucked(f: &mut Flow, st: &State) {
    let c = f.c;
    let playing = st.track.as_ref().is_some_and(|t| t.playing);
    let battery = st.battery.filter(|b| b.charging || b.percent <= 20);
    let active = playing || st.timer.is_some() || !st.in_use.microphone.is_empty() || !st.in_use.camera.is_empty() || battery.is_some();
    f.add(if active { 160.0 } else { 130.0 }, |ui, r| {
        let y = r.cy();
        let rail = rect(r.cx() - 15.0, y - 1.0, 30.0, 2.0);
        if let Some(t) = &st.timer {
            let frac = (t.left().as_secs_f32() / t.total.max(1) as f32).clamp(0.0, 1.0);
            ui.p.fill(rail, 1.0, c.track);
            let col = if t.paused.is_some() { c.dim } else { c.accent };
            ui.p.fill(rect(rail.x, rail.y, (rail.w * frac).max(2.0), rail.h), 1.0, col);
        } else {
            let col = match st.pill() {
                Pill::Next(..) => c.accent,
                Pill::Agents if st.busy_agents().iter().any(|a| a.phase.waits()) => c.warn,
                _ => Color::WHITE.alpha(0.55),
            };
            ui.p.fill_gradient(rail, 1.0, &[(0.0, col.alpha(0.12)), (0.5, col), (1.0, col.alpha(0.12))], true);
        }
        if playing {
            ui.out.wave = Some((rect(r.x + 10.0, y - 3.0, 15.0, 6.0), on_black(music_color(st))));
        } else if let Some(b) = battery {
            let col = if b.charging { c.good } else { c.warn };
            ui.p.fill(rect(r.x + 11.0, y - 1.5, 9.0, 3.0), 1.5, col);
        }
        privacy(ui, st, r.right() - 12.0, y, 1.7);
    });
}

/// What the island tells at its end, next to what it is about.
enum End<'a> {
    Clock,
    Weather(f32, &'static str),
    Unread(usize),
    Limit(&'a smooth_core::usage::Plan, smooth_core::usage::Window),
}
/// The ones that matter most first. `clock`: the time is not there already.
fn ends(st: &State, clock: bool) -> Vec<End<'_>> {
    let mut v = vec![];
    if st.cfg.bar.dynamic_island && st.cfg.bar.island_clock {
        if clock {
            v.push(End::Clock);
        } else if let Some(w) = &st.weather {
            v.push(End::Weather(w.temp, sky_glyph(w.sky, w.day)));
        }
        if st.unread() > 0 && st.cfg.home.notifications {
            v.push(End::Unread(st.unread().min(99)));
        }
    }
    v.extend(quotas(st).into_iter().map(|(p, w)| End::Limit(p, w)));
    v
}
/// One of them with the fine line before it.
fn end(f: &mut Flow, st: &State, e: &End) {
    if let End::Limit(p, w) = e {
        return quota_chip(f, st, p, w);
    }
    let c = f.c;
    f.gap(12.0);
    f.add(12.0, |ui, r| ui.p.fill(rect(r.x, r.cy() - 7.0, 1.0, 14.0), 0.5, Color::WHITE.alpha(0.16)));
    match e {
        End::Clock => f.sized(&st.bar_clock(), &st.bar_clock_sample(), 14.0, 600, c.text),
        End::Weather(t, sky) => {
            f.text(sky, 14.0, 400, c.text);
            f.gap(5.0);
            f.text(&degrees(st, *t), 13.5, 600, c.text);
        }
        End::Unread(n) => {
            f.icon(g::BELL, 13.0, c.accent);
            f.gap(5.0);
            f.sized(&n.to_string(), if *n > 9 { "88" } else { "8" }, 13.0, 600, c.text);
        }
        End::Limit(..) => {}
    }
}
fn end_w(f: &Flow, st: &State, e: &End) -> f32 {
    let mut all = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h };
    end(&mut all, st, e);
    all.x
}
/// Drop the least important ones, until what has to go is gone.
fn fit(f: &Flow, st: &State, v: &mut Vec<End>, cut: &mut f32) {
    while *cut > 0.0 {
        let Some(e) = v.pop() else { break };
        *cut -= end_w(f, st, &e);
    }
}

/// What is left of Claude Code and Codex, for the end of the island.
fn quotas(st: &State) -> Vec<(&smooth_core::usage::Plan, smooth_core::usage::Window)> {
    let shown = st.cfg.bar.dynamic_island && st.cfg.bar.island_quota;
    let of = |id: &str| on_bar(st).find(|(p, _)| shown && p.id == id);
    ["claude", "codex"].into_iter().filter_map(of).collect()
}
const QUOTA_RING: f32 = 22.0;
/// A fine line, a ring around the logo of the program and the number.
fn quota_chip(f: &mut Flow, st: &State, p: &smooth_core::usage::Plan, w: &smooth_core::usage::Window) {
    const CLAUDE: Color = Color { r: 0.851, g: 0.467, b: 0.341, a: 1.0 };
    let c = f.c;
    let v = w.used / 100.0;
    let shown = st.cfg.ai.shown(v);
    let own = if p.id == "claude" { CLAUDE } else { Color::WHITE.alpha(0.86) };
    let col = if v > 0.8 { load_color(&c, v) } else { own };
    f.gap(12.0);
    f.add(12.0, |ui, r| ui.p.fill(rect(r.x, r.cy() - 7.0, 1.0, 14.0), 0.5, Color::WHITE.alpha(0.16)));
    f.add(QUOTA_RING, |ui, r| limit_ring(ui, st, p, r, (9.6, 2.2), (shown, col, load_track(&c, v))));
    f.gap(6.0);
    f.sized(&percent(shown), "88%", 12.5, 600, c.text);
}
/// A ring with the logo of the program in it, if that is here. `size`: radius and width.
fn limit_ring(ui: &mut Ui, st: &State, p: &smooth_core::usage::Plan, r: Rect, size: (f32, f32), (shown, col, track): (f32, Color, Color)) {
    ui.p.ring(r.cx(), r.cy(), size.0, size.1, shown, col, track);
    if let Some(b) = st.maker_app(&p.maker).and_then(|a| st.icon(&a.id)) {
        let s = size.0 * 1.22;
        ui.p.image_fit(&b, r.center(s, s), 1.0);
    }
}

fn idle(f: &mut Flow, st: &State, mode: IslandMode, cut: f32) {
    let compact = mode == IslandMode::Compact;
    let mut ends = if compact { vec![] } else { ends(st, false) };
    let mut cut = cut;
    fit(f, st, &mut ends, &mut cut);
    let c = f.c;
    let battery = st.battery.filter(|b| b.charging || b.percent <= 20);
    let (font, side) = match mode {
        IslandMode::Full => (17.0, 44.0),
        IslandMode::Rest => (15.0 * roomy(st).1, 36.0 * roomy(st).0),
        _ => (12.5, 24.0),
    };
    f.gap(if ends.is_empty() { side } else { 18.0 });
    if let Some(b) = battery {
        let col = if b.charging { c.good } else { c.warn };
        f.icon(battery_glyph(&b), font + 1.0, col);
        f.gap(4.0);
        f.sized(&format!("{}%", b.percent), "88%", font - 1.0, 600, col);
    } else if !compact {
        let d = st.today();
        f.text(&format!("{} {}", weekday_short(d.weekday()), d.d), font - 1.0, 500, c.dim);
    }
    if battery.is_some() || !compact {
        f.add(19.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 1.7, c.accent));
    }
    let time = st.bar_clock();
    let w = f.sh.measure(&st.bar_clock_sample(), font, 600, None).0.ceil() + 2.0;
    f.add(w, |ui, r| ui.center(&time, r, font, 600, c.text));
    for e in &ends {
        end(f, st, e);
    }
    // With something at its end it needs no black there.
    f.gap(if ends.is_empty() { side } else { 18.0 });
}

fn pill(f: &mut Flow, st: &State, monitor: isize) {
    pill_in(f, st, monitor, st.island_visual(monitor), st.islands.get(&monitor).and_then(|i| i.room));
}
/// `room`: how wide it may be. It gives up the black in its middle for that, but nothing else.
fn pill_in(f: &mut Flow, st: &State, monitor: isize, mode: IslandMode, room: Option<f32>) {
    if st.cfg.bar.dynamic_island {
        f.c = di_palette(f.c);
        if let Some(ui) = &mut f.ui {
            ui.c = f.c;
        }
        if mode == IslandMode::Tucked {
            return tucked(f, st);
        }
    }
    let cut = room.filter(|_| matches!(mode, IslandMode::Rest | IslandMode::Compact)).map_or(0.0, |room| {
        let mut all = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h };
        pill_content(&mut all, st, monitor, mode, 0.0);
        (all.x + lights_w(st, mode) - room).max(0.0)
    });
    pill_content(f, st, monitor, mode, cut);
    if st.cfg.bar.dynamic_island {
        let lights = u8::from(!st.in_use.camera.is_empty()) + u8::from(!st.in_use.microphone.is_empty());
        if lights > 0 {
            let radius = if mode == IslandMode::Compact { 2.0 } else { 2.5 };
            f.add(radius * (4.5 * f32::from(lights) + 2.0), |ui, r| privacy(ui, st, r.right() - radius * 5.5, r.cy(), radius));
        }
    }
}

/// The room the privacy lights take.
fn lights_w(st: &State, mode: IslandMode) -> f32 {
    let lights = u8::from(!st.in_use.camera.is_empty()) + u8::from(!st.in_use.microphone.is_empty());
    let radius = if mode == IslandMode::Compact { 2.0 } else { 2.5 };
    if lights > 0 {
        radius * (4.5 * f32::from(lights) + 2.0)
    } else {
        0.0
    }
}
/// Title and artist, one above the other.
fn song(ui: &mut Ui, st: &State, t: &smooth_platform::media::Track, r: Rect) {
    let c = ui.c;
    let title = if t.artist.is_empty() { rect(r.x, r.cy() - 9.0, r.w, 18.0) } else { rect(r.x, r.y, r.w, 17.0) };
    let style = Ui::style(13.0, 600, c.text, Align::Left);
    if ui.p.measure(&t.title, 13.0, 600) > r.w && st.cfg.look.marquee && st.animations_on() {
        ui.out.marquee = Some((title, t.title.clone(), style));
    } else {
        ui.p.text(&t.title, title, style);
    }
    if !t.artist.is_empty() {
        ui.text(&t.artist, rect(r.x, r.y + 16.0, r.w, 16.0), 11.5, 400, c.dim);
    }
}
/// The open island around a song, without what else plays.
fn music_height(st: &State) -> f32 {
    if st.track.as_ref().is_some_and(|t| t.duration > 0.0) {
        96.0
    } else {
        76.0
    }
}
/// One more player, in a list below the song.
pub const PLAYER_H: f32 = 40.0;
fn others_height(st: &State) -> f32 {
    match st.others().len() {
        0 => 0.0,
        n => n as f32 * PLAYER_H + 8.0,
    }
}
/// Everything else that plays: a click shows that one instead, the key at the end pauses it.
pub fn players(ui: &mut Ui, mut a: Rect) {
    use smooth_platform::media::{Button, Cmd};
    let (st, c) = (ui.st, ui.c);
    for p in st.others() {
        let r = a.cut_top(PLAYER_H).inset(0.0, 2.0);
        let name = st.player_name(&p.app);
        ui.p.fill(r, 12.0, c.card);
        ui.spot(r, &format!("{}: {name}", tr("Show")), 12.0, Act::Media(Cmd::Follow(p.key))).detail = p.title.clone();
        let mut q = r.inset(8.0, 0.0);
        ui.picture(&IconRef::App(p.app.clone()), q.cut_left(22.0).center(22.0, 22.0));
        q.cut_left(9.0);
        if p.can_play_pause {
            let k = q.cut_right(28.0).center(26.0, 26.0);
            let (glyph, label, b) = if p.playing { (g::PAUSE, tr("Pause"), Button::Pause) } else { (g::PLAY, tr("Play"), Button::Play) };
            ui.icon_button(k, glyph, label, Act::Media(Cmd::Preview(p.key, b))).detail = name.clone();
            q.cut_right(6.0);
        }
        let w = (ui.p.measure(&name, 11.5, 400).ceil() + 2.0).min(q.w * 0.4);
        ui.right(&name, q.cut_right(w), 11.5, 400, c.dim);
        q.cut_right(10.0);
        ui.text(&p.title, q, 12.5, 600, if p.playing { c.text } else { c.dim });
    }
}
/// The open island with a song: what it is, the keys, and the whole length of it to pick a place on.
fn music(f: &mut Flow, st: &State, t: &smooth_platform::media::Track) {
    use smooth_platform::media::Cmd;
    const KEY: f32 = 28.0;
    let c = f.c;
    let mc = on_black(music_color(st));
    let timed = t.duration > 0.0;
    let art = if timed { 68.0 } else { 54.0 };
    let high = music_height(st);
    let more = others_height(st) > 0.0;
    f.gap(if timed { 14.0 } else { 11.0 });
    f.add(art, |ui, r| {
        let (r, round) = (rect(r.x, r.y, r.w, high).center(art, art), 14.0);
        match &st.cover {
            Some(k) => ui.p.image(&k.1, r, round, 1.0),
            None => ui.picture(&IconRef::App(t.app.clone()), r),
        }
        ui.p.stroke(r, round, 0.8, Color::WHITE.alpha(0.14));
    });
    f.gap(14.0);
    let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
    // Group similar titles so the transport controls remain steady between tracks.
    let words = ((w / 32.0).ceil() * 32.0).clamp(160.0, 256.0);
    f.add(words + 12.0 + 20.0 + 12.0 + 3.0 * KEY + 4.0, |ui, r| {
        if more {
            players(ui, rect(r.x - art - 14.0, r.y + high - 4.0, r.w + art + 14.0, r.h - high));
        }
        let r = rect(r.x, r.y, r.w, high);
        let mut top = rect(r.x, r.y + if timed { 15.0 } else { (r.h - 34.0) / 2.0 }, r.w, 34.0);
        let under = top.bottom() + 9.0;
        song(ui, st, t, rect(top.x, top.y + 1.0, words, 32.0));
        top.cut_left(words + 12.0);
        let wave = top.cut_left(20.0);
        if t.playing {
            ui.out.wave = Some((wave.center(20.0, 16.0), mc));
        } else {
            ui.p.fill(wave.center(14.0, 2.0), 1.0, mc.alpha(0.6));
        }
        top.cut_left(12.0);
        // Their places stay, also when a player cannot skip.
        let [prev, play, next] = [0.0, KEY + 2.0, 2.0 * (KEY + 2.0)].map(|x| rect(top.x + x, top.y, KEY, top.h).center(KEY, KEY));
        for (can, r, glyph, label, cmd) in [(t.can_prev, prev, g::PREV, tr("Previous"), Cmd::Prev), (t.can_next, next, g::NEXT, tr("Next"), Cmd::Next)] {
            if can {
                ui.p.icon(glyph, r, 13.0, c.text.alpha(0.8));
                ui.spot(r, label, KEY / 2.0, Act::Media(cmd));
            }
        }
        let (glyph, label) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
        let tint = mc.mix(Color::WHITE, 0.70);
        ui.p.fill_gradient(play, KEY / 2.0, &[(0.0, tint.mix(Color::WHITE, 0.55)), (1.0, tint)], false);
        ui.p.icon(glyph, play, 12.0, Color::BLACK);
        ui.spot(play, label, KEY / 2.0, Act::Media(Cmd::Toggle));
        if timed {
            seek(ui, t, rect(r.x, under, r.w, 20.0), mc);
        }
    });
    f.gap(18.0);
}
/// Where the song is, how long it is, and in between a line that can be taken.
fn seek(ui: &mut Ui, t: &smooth_platform::media::Track, mut r: Rect, tint: Color) {
    let c = ui.c;
    let long = countdown(t.duration as i64);
    let w = ui.p.measure(&long, 11.0, 500).ceil() + 2.0;
    let now = t.now().clamp(0.0, t.duration);
    ui.text(&countdown(now as i64), r.cut_left(w), 11.0, 500, c.dim);
    ui.right(&long, r.cut_right(w), 11.0, 500, c.dim);
    let line = r.inset(9.0, 0.0);
    let v = (now / t.duration) as f32;
    let bar = rect(line.x, line.cy() - 2.0, line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill_gradient(rect(bar.x, bar.y, (bar.w * v).max(4.0), bar.h), 2.0, &[(0.0, tint), (1.0, tint.mix(Color::WHITE, 0.28))], true);
    if t.can_seek {
        ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.5, Color::WHITE);
        let s = ui.spot(line, tr("Position"), 0.0, Act::Slide(Slide::Seek));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
        s.detail = countdown(now as i64);
    }
}
fn pill_content(f: &mut Flow, st: &State, monitor: isize, mode: IslandMode, cut: f32) {
    let di = st.cfg.bar.dynamic_island;
    let c = f.c;
    if matches!(mode, IslandMode::Rest | IslandMode::Compact) {
        // Something small on the left, its state on the right, and black in between.
        let rest = mode == IslandMode::Rest;
        let (wide, high) = roomy(st);
        let middle = if rest { 170.0 } else { 104.0 } * wide;
        let least = if rest { 34.0 } else { 20.0 };
        match st.pill() {
            Pill::Idle => return idle(f, st, mode, cut),
            Pill::Media => {
                let Some(t) = &st.track else { return };
                let mc = music_color(st);
                let (art, round) = if rest { (30.0 * high, 8.5 * high) } else { (21.0, 6.0) };
                f.gap(if rest { 8.0 } else { 6.0 });
                let other = st.others().first().map(|p| p.app.clone()).filter(|_| st.cfg.bar.dynamic_island);
                let second = if rest { 18.0 * high } else { 13.0 };
                f.add(art + if other.is_some() { second * 0.55 } else { 0.0 }, |ui, r| {
                    let r = rect(r.x, r.y, art, r.h).center(art, art);
                    match &st.cover {
                        Some(k) => ui.p.image(&k.1, r, round, 1.0),
                        None => ui.picture(&IconRef::App(t.app.clone()), r),
                    }
                    ui.p.stroke(r, round, 0.6, Color { r: 1.0, g: 1.0, b: 1.0, a: 0.14 });
                    if let Some(app) = other {
                        // Something else plays as well: its icon leans on the cover.
                        let b = rect(r.right() - second * 0.5, r.bottom() - second + 1.0, second, second);
                        ui.p.circle(b.cx(), b.cy(), second * 0.5 + 1.5, Color::BLACK);
                        ui.picture(&IconRef::App(app), b.center(second * 0.8, second * 0.8));
                    }
                });
                // The song fills the middle. Where there is little room its name gets shorter, then
                // what is at the end goes one by one, and the name last.
                let mut ends = if rest { ends(st, true) } else { vec![] };
                let (size, small) = if rest { (13.0 * high.min(1.1), 11.0 * high.min(1.1)) } else { (12.0, 0.0) };
                let words = if rest {
                    let w = f.sh.measure(&t.title, size, 600, None).0.max(f.sh.measure(&t.artist, small, 400, None).0) + 2.0;
                    // In steps, so that it does not change its size with every song.
                    ((w / 24.0).ceil() * 24.0).clamp(72.0, (190.0 * wide).max(96.0))
                } else {
                    middle
                };
                const FEWEST: f32 = 56.0;
                let mut left = words - cut;
                while left < FEWEST {
                    let Some(e) = ends.pop() else { break };
                    left += end_w(f, st, &e);
                }
                if left < FEWEST {
                    f.gap(left.clamp(least, FEWEST));
                } else {
                    let (before, after) = if rest { (10.0, 12.0) } else { (8.0, 8.0) };
                    f.gap(before);
                    f.add(left.min(words) - if rest { 0.0 } else { before + after }, |ui, r| {
                        if rest && !t.artist.is_empty() {
                            let (a, b) = (size + 4.0, small + 4.0);
                            let y = (r.h - a - b) / 2.0;
                            ui.text(&t.title, rect(r.x, y, r.w, a), size, 600, c.text);
                            ui.text(&t.artist, rect(r.x, y + a, r.w, b), small, 400, c.dim);
                        } else {
                            ui.text(&t.title, r, size, 600, c.text);
                        }
                    });
                    f.gap(after);
                }
                let wave = if rest { (26.0, 18.0) } else { (19.0, 13.0) };
                f.add(wave.0, |ui, r| {
                    if t.playing {
                        ui.out.wave = Some((r.center(wave.0, wave.1), on_black(mc)));
                    } else {
                        ui.p.icon(g::PAUSE, r, wave.1 - 3.0, c.dim);
                    }
                });
                for e in &ends {
                    end(f, st, e);
                }
                f.gap(if rest { 14.0 } else { 10.0 });
                return;
            }
            Pill::Timer => {
                let Some(t) = &st.timer else { return };
                let left = t.left().as_secs_f32();
                let r0 = if rest { 11.0 } else { 8.0 };
                f.gap(if rest { 9.0 } else { 7.0 });
                f.add(r0 * 2.0 + 2.0, |ui, r| {
                    ui.p.ring(r.cx(), r.cy(), r0, 2.4, left / t.total.max(1) as f32, c.accent, c.track);
                });
                let what = if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                };
                let w = f.sh.measure(what, 12.5, 500, None).0.ceil() + 2.0;
                let mut ends = if rest { ends(st, true) } else { vec![] };
                let mut cut = cut;
                fit(f, st, &mut ends, &mut cut);
                if cut > 0.0 {
                    f.gap(least);
                } else {
                    f.gap(8.0);
                    f.add(w, |ui, r| ui.text(what, r, 12.5, 500, c.dim));
                    f.gap(16.0);
                }
                f.sized(&countdown(left.ceil() as i64), &countdown(t.total), if rest { 14.0 } else { 12.5 }, 600, c.accent);
                for e in &ends {
                    end(f, st, e);
                }
                f.gap(if rest { 14.0 } else { 11.0 });
                return;
            }
            Pill::Next(start, title) => {
                let min = (start - st.now + 59) / 60;
                f.gap(10.0);
                f.icon(g::CALENDAR, 12.5, c.accent);
                f.gap(6.0);
                // Keep the ETA visible even for long meeting names.
                let w = f.sh.measure(&title, 12.0, 600, None).0.min(110.0).ceil() + 1.0;
                f.add(w, |ui, r| ui.text(&title, r, 12.0, 600, c.text));
                f.gap(7.0);
                if min > 0 {
                    f.sized(&span(min * 60), &span(88 * 60), 11.5, 600, c.dim);
                } else {
                    f.text(tr("now"), 11.5, 600, c.dim);
                }
                let mut ends = if rest { ends(st, true) } else { vec![] };
                let mut cut = cut;
                fit(f, st, &mut ends, &mut cut);
                for e in &ends {
                    end(f, st, e);
                }
                f.gap(if ends.is_empty() { 10.0 } else { 14.0 });
                return;
            }
            Pill::Agents => {
                let list = st.busy_agents();
                let label = match list[..] {
                    [a] => a.title.clone(),
                    _ => format!("{} {}", list.len(), tr("agents")),
                };
                f.gap(10.0);
                f.icon(g::CODE, 12.5, if list.iter().any(|a| a.phase.waits()) { c.warn } else { c.accent });
                f.gap(6.0);
                let w = f.sh.measure(&label, 12.0, 600, None).0.min(150.0).ceil() + 1.0;
                f.add(w, |ui, r| ui.text(&label, r, 12.0, 600, c.text));
                let mut ends = if rest { ends(st, true) } else { vec![] };
                let mut cut = cut;
                fit(f, st, &mut ends, &mut cut);
                for e in &ends {
                    end(f, st, e);
                }
                f.gap(if ends.is_empty() { 10.0 } else { 14.0 });
                return;
            }
            _ => {}
        }
    }
    match st.pill() {
        Pill::Idle if di => idle(f, st, mode, cut),
        Pill::Idle => {
            f.gap(18.0);
            f.add(8.0, |ui, r| ui.p.circle(r.cx(), r.cy(), 3.5, c.accent));
            f.gap(9.0);
            f.text(&greeting(st), 13.5, 600, c.text);
            f.gap(20.0);
        }
        Pill::Agents => {
            let list = st.busy_agents();
            let Some(a) = list.first() else { return };
            let waits = a.phase.waits();
            f.gap(11.0);
            f.add(26.0, |ui, r| match st.t3() {
                Some(a) => ui.picture(&IconRef::App(a.id.clone()), r.center(26.0, 26.0)),
                None => ui.p.icon(g::CODE, r, 16.0, c.dim),
            });
            f.gap(10.0);
            let n = list.len() as u64;
            let title = match n {
                1 => a.title.clone(),
                _ if waits => plural(n, "agent waits for you", "agents wait for you"),
                _ => plural(n, "agent at work", "agents at work"),
            };
            let w = f.sh.measure(&title, 13.0, 600, None).0.ceil() + 2.0;
            f.add(w.clamp(60.0, 230.0), |ui, r| {
                if n > 1 {
                    return ui.text(&title, r, 13.0, 600, if waits { c.warn } else { c.text });
                }
                ui.text(&title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(doing(a.phase), rect(r.x, 23.0, r.w, 16.0), 11.5, 400, if waits { c.warn } else { c.dim });
            });
            f.gap(18.0);
        }
        Pill::Media => {
            let Some(t) = &st.track else { return };
            if di {
                return music(f, st, t);
            }
            let mc = music_color(st);
            let art = 30.0;
            f.gap(8.0);
            f.add(art, |ui, r| {
                let r = r.center(art, art);
                match &st.cover {
                    Some(k) => ui.p.image(&k.1, r, 8.5, 1.0),
                    None => ui.picture(&IconRef::App(t.app.clone()), r),
                }
            });
            f.gap(10.0);
            let w = f.sh.measure(&t.title, 13.0, 600, None).0.max(f.sh.measure(&t.artist, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w.clamp(60.0, 210.0), |ui, r| song(ui, st, t, rect(r.x, (r.h - 32.0) / 2.0, r.w, 32.0)));
            f.gap(14.0);
            f.add(26.0, |ui, r| ui.out.wave = Some((r.center(r.w, 20.0), mc)));
            f.gap(16.0);
        }
        Pill::Timer => {
            let Some(t) = &st.timer else { return };
            let left = t.left().as_secs_f32();
            f.gap(10.0);
            f.add(28.0, |ui, r| {
                ui.p.ring(r.cx(), r.cy(), 12.0, 3.0, left / t.total.max(1) as f32, c.accent, c.track);
                ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, r, 11.0, c.dim);
            });
            f.gap(10.0);
            f.sized(&countdown(left.ceil() as i64), &countdown(t.total), 15.0, 600, c.text);
            f.gap(8.0);
            f.text(
                if t.paused.is_some() {
                    tr("Paused")
                } else if t.focus {
                    tr("Focus")
                } else {
                    tr("Timer")
                },
                12.5,
                400,
                c.dim,
            );
            f.gap(10.0);
            f.add(30.0, |ui, r| {
                let r = r.center(30.0, 30.0);
                let (gl, l) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
                ui.icon_button(r, gl, l, Act::TimerPause);
            });
            f.gap(8.0);
        }
        Pill::Toast => {
            let Some(Toast { note: n, also, .. }) = &st.toast else { return };
            // Those before it in the same conversation, and those still to come.
            let more = also.len() + st.waiting.len();
            f.gap(16.0);
            f.add(32.0, |ui, r| match smooth_core::color::Color::parse(&n.body) {
                _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(34.0, 34.0)),
                Some(picked) => ui.p.fill(r.center(30.0, 30.0), 9.0, picked),
                None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(26.0, 26.0)),
                None => ui.p.icon(g::BELL, r, 20.0, c.dim),
            });
            f.gap(13.0);
            let body = n.body.replace('\n', " · ");
            let w = f.sh.measure(&n.title, 13.5, 600, None).0.max(f.sh.measure(&body, 12.5, 400, None).0).clamp(150.0, if di { 380.0 } else { 330.0 }).ceil() + 2.0;
            f.add(w, |ui, r| {
                let by = di && !n.title.is_empty() && !body.is_empty() && n.app != n.title;
                let mut top_y = (r.h - if by { 52.0 } else { 38.0 }) / 2.0;
                if by {
                    ui.text(&n.app, rect(r.x, top_y, r.w, 14.0), 10.5, 600, c.faint);
                    top_y += 14.0;
                }
                ui.text(if n.title.is_empty() { &n.app } else { &n.title }, rect(r.x, top_y, r.w, 20.0), 13.5, 600, c.text);
                ui.text(if body.is_empty() { &n.app } else { &body }, rect(r.x, top_y + 20.0, r.w, 18.0), 12.5, 400, c.dim);
            });
            f.gap(8.0);
            if more > 0 {
                let text = format!("+{}", more.min(99));
                let w = f.sh.measure(&text, 11.5, 600, None).0.ceil() + 14.0;
                f.add(w, |ui, r| {
                    let r = r.center(w, 20.0);
                    ui.p.fill(r, 10.0, c.track);
                    ui.center(&text, r, 11.5, 600, c.text);
                });
                f.gap(4.0);
            }
            f.add(30.0, |ui, r| {
                ui.icon_button(r.center(28.0, 28.0), g::CLOSE, tr("Dismiss"), Act::NoteDismiss(n.id));
            });
            f.gap(12.0);
        }
        Pill::Shot => {
            let Some((shot, item, place)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?, shot_place(st, monitor)?))) else { return };
            f.gap(SHOT_GAP);
            f.add(place.w, |ui, r| {
                let r = r.center(place.w, place.h);
                match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
                    Some(b) if !shot.away => {
                        ui.p.image(&b, r, SHOT_ROUND, 1.0);
                        ui.p.stroke(r, SHOT_ROUND, 1.0, c.line);
                    }
                    // Its place, until it is there.
                    _ => ui.p.fill(r, SHOT_ROUND, c.track),
                }
            });
            f.gap(11.0);
            let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
            let w = f.sh.measure(title, 13.0, 600, None).0.max(f.sh.measure(sub, 11.5, 400, None).0).ceil() + 2.0;
            f.add(w, |ui, r| {
                ui.text(title, rect(r.x, 6.0, r.w, 18.0), 13.0, 600, c.text);
                ui.text(sub, rect(r.x, 23.0, r.w, 16.0), 11.5, 400, c.dim);
            });
            f.gap(20.0);
        }
        Pill::Code => {
            let Some(k) = &st.code else { return };
            if di {
                // Who sent it, the code, and the one thing to do with it.
                let tint = if k.copied { c.good } else { c.accent };
                f.gap(11.0);
                f.add(36.0, |ui, r| {
                    let r = r.center(36.0, 36.0);
                    ui.p.fill(r, 18.0, tint.alpha(0.22));
                    ui.p.icon(g::KEY, r, 16.0, tint);
                });
                f.gap(12.0);
                let digits = spaced(&k.digits);
                let from = format!("{} {}", tr("Code from"), k.from);
                let w = f.sh.measure(&digits, 20.0, 700, None).0.max(f.sh.measure(&from, 11.5, 400, None).0.min(190.0)).ceil() + 2.0;
                f.add(w, |ui, r| {
                    let top = (r.h - 42.0) / 2.0;
                    ui.text(&from, rect(r.x, top, r.w, 16.0), 11.5, 400, c.dim);
                    ui.text(&digits, rect(r.x, top + 16.0, r.w, 26.0), 20.0, 700, c.text);
                });
                f.gap(18.0);
                let label = if k.copied { tr("Copied") } else { tr("Copy") };
                // As wide as the longer word, so that a click changes nothing but the colour.
                let w = [tr("Copied"), tr("Copy")].map(|l| f.sh.measure(l, 12.5, 600, None).0).into_iter().fold(0.0, f32::max).ceil() + 28.0;
                f.add(w, |ui, r| {
                    let r = r.center(w, 32.0);
                    ui.p.fill(r, 16.0, if k.copied { tint.alpha(0.22) } else { Color::WHITE });
                    ui.center(label, r, 12.5, 600, if k.copied { tint } else { Color::BLACK });
                });
                f.gap(13.0);
                return;
            }
            f.gap(18.0);
            f.icon(g::KEY, 14.0, c.dim);
            f.gap(9.0);
            f.text(&spaced(&k.digits), 16.0, 600, c.text);
            f.gap(10.0);
            f.icon(if k.copied { g::CHECK } else { g::COPY }, 14.0, if k.copied { c.good } else { c.dim });
            f.gap(18.0);
        }
        Pill::Level(what) => {
            let (icon, v, quiet) = match what {
                Level::Volume => (volume_glyph(st), if st.sound.muted { 0.0 } else { st.sound.volume }, st.sound.muted),
                Level::Brightness => (g::SUN, st.light, false),
            };
            let bar_col = if quiet {
                c.bad
            } else if what == Level::Volume && v > 0.85 {
                c.warn
            } else {
                c.accent
            };
            f.gap(16.0);
            f.icon(icon, 16.0, if quiet { c.bad } else { c.text });
            f.gap(12.0);
            f.add(130.0, |ui, r| {
                let b = rect(r.x, r.cy() - 2.5, r.w, 5.0);
                ui.p.fill(b, 2.5, c.track);
                if v > 0.0 {
                    let fw = (b.w * v).max(5.0);
                    if di {
                        ui.p.fill(rect(b.x - 1.0, b.y - 1.0, fw + 2.0, b.h + 2.0), 3.5, bar_col.alpha(0.24));
                    }
                    ui.p.fill(rect(b.x, b.y, fw, b.h), 2.5, bar_col);
                }
            });
            f.gap(12.0);
            f.sized(&percent(v), "100%", 13.0, 600, c.text);
            f.gap(16.0);
        }
        Pill::Next(start, title) => {
            let min = (start - st.now + 59) / 60;
            f.gap(16.0);
            f.icon(g::CALENDAR, 15.0, c.accent);
            f.gap(10.0);
            let w = f.sh.measure(&title, 13.0, 600, None).0.min(210.0).ceil() + 1.0;
            f.add(w, |ui, r| ui.text(&title, r, 13.0, 600, c.text));
            f.gap(8.0);
            f.text(&if min > 0 { tr("in {}").replace("{}", &format!("{min} {}", tr("min"))) } else { tr("now").to_string() }, 12.5, 400, c.dim);
            f.gap(18.0);
        }
    }
}

/// `482913` → `482 913`.
pub fn spaced(d: &str) -> String {
    let n = d.chars().count();
    if n < 5 || d.contains(['-', ' ']) {
        return d.into();
    }
    d.chars().take(n / 2).chain([' ']).chain(d.chars().skip(n / 2)).collect()
}

/// A one-time code from a notification.
pub fn code(ui: &mut Ui) {
    let Some(k) = &ui.st.code else { return };
    let c = ui.c;
    let mut a = ui.p.area().inset(22.0, 20.0);
    let mut head = a.cut_top(22.0);
    ui.icon_button(head.cut_right(24.0), g::CLOSE, tr("Close"), Act::Close);
    ui.p.icon(g::KEY, head.cut_left(18.0), 14.0, c.dim);
    head.cut_left(8.0);
    ui.text(&tr("Code from {}").replace("{}", &k.from), head, 13.0, 400, c.dim);
    a.cut_top(16.0);
    let row = a.cut_top(60.0);
    let n = k.digits.chars().count();
    let half = if n >= 5 { n / 2 } else { n };
    let (w, gap, mid) = (((row.w - 16.0) / n as f32 - 6.0).min(48.0), 6.0, 14.0);
    let total = n as f32 * w + (n as f32 - 1.0) * gap + if half < n { mid - gap } else { 0.0 };
    let mut x = row.cx() - total / 2.0;
    for (i, ch) in k.digits.chars().enumerate() {
        let r = rect(x, row.y, w, row.h);
        ui.p.fill(r, 13.0, if k.copied { c.good.alpha(0.22) } else { c.card });
        ui.center(&ch.to_string(), r, 28.0, 600, if k.copied { c.good } else { c.text });
        x += w + if i + 1 == half { mid } else { gap };
    }
    let b = a.cut_bottom(38.0);
    let (gl, l) = if k.copied { (g::CHECK, tr("Copied")) } else { (g::COPY, tr("Copy")) };
    ui.button(b, Some(gl), l, if k.copied { Kind::Normal } else { Kind::Primary }, Act::CopyCode);
}

#[cfg(test)]
mod tests {
    #[test]
    fn even_dark_covers_remain_visible_on_black() {
        use smooth_core::color::{rgb, Color};
        for color in [Color::BLACK, rgb(0x151736), rgb(0x000075), rgb(0xffcd32)] {
            assert!(super::on_black(color).contrast(Color::BLACK) >= 4.5);
        }
    }
    #[test]
    fn show_desktop_is_a_button_without_a_panel() {
        use super::*;
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let st = State::new(Default::default(), look);
        assert!(matches!(whole(&st, Island::ShowDesktop), Some((_, Act::ShowDesktop))));
    }

    #[test]
    fn codes_are_split_in_half() {
        assert_eq!(super::spaced("482913"), "482 913");
        assert_eq!(super::spaced("1234"), "1234");
        assert_eq!(super::spaced("AB-12-CD"), "AB-12-CD");
    }
    #[test]
    fn disk_color_respects_free_space() {
        const GB: u64 = 1_000_000_000;
        let c = smooth_core::color::Palette::new(true, smooth_core::color::Color { r: 0.4, g: 0.5, b: 1.0, a: 1.0 }, 1.0);
        assert_eq!(super::disk_color(&c, 91 * GB, 450 * GB), c.accent);
        assert_eq!(super::disk_color(&c, 20 * GB, 200 * GB), c.warn);
        assert_eq!(super::disk_color(&c, 8 * GB, 128 * GB), c.bad);
        assert_eq!(super::disk_color(&c, 0, 0), c.accent);
    }
}
