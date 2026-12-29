//! The Dynamic Island: a black capsule at the top of the screen that says one thing at a time.
//!
//! Everything in it stands on one grid. On the left a disc that fills the round end of the capsule, with a
//! ring around it for whatever runs: a song, a timer, a battery. Then up to two lines of words, then what
//! can be done, then what else is worth knowing. A card, for what needs more room, has a square with the
//! same margin on all sides in place of the disc.
use super::bar::{battery_glyph, countdown_like, degrees, doing, load_color, load_track, music_color, on_bar, percent, sky_glyph, song, spaced, volume_glyph, Flow};
use crate::state::*;
use crate::ui::*;
use smooth_core::bubble::Level;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Amount, Island};
use smooth_core::date::countdown;
use smooth_core::i18n::{capital, long_date, plural, span, tr, weekday_short};
use smooth_core::usage::{Plan, Window};
use smooth_core::{rect, Rect};
use smooth_platform::media::{Button, Cmd, Track};
use std::time::Duration;

/// Heights: one line, a card, and a card with the line of a song.
const LINE: f32 = 50.0;
const CARD: f32 = 72.0;
const PLAYER: f32 = 96.0;
/// What is around the square of a card, and its corners: those of the card less the margin.
const PAD: f32 = 12.0;
pub const ROUND: f32 = 16.0;
/// A key, and the gap to the next one.
const KEY: f32 = 32.0;
const NEAR: f32 = 4.0;
/// The type: a name, what is said about it, and a figure that matters.
const NAME: f32 = 13.0;
const SUB: f32 = 11.5;
const FIGURE: f32 = 20.0;
/// The two lines of words, one above the other.
const WORDS: f32 = 34.0;
/// How high a block at the end is, and the ground of what waits for the user.
const BLOCK: f32 = 26.0;
/// Between what it is about and the first block.
const AIR: f32 = 6.0;
pub const ALERT: Color = Color { r: 0.86, g: 0.14, b: 0.17, a: 1.0 };
/// Words narrower than this say nothing.
const FEWEST: f32 = 56.0;

/// How often what it shows moves on by itself, in a mode; None: not at all.
pub fn beat(st: &State, mode: IslandMode) -> Option<Duration> {
    let song = || st.track.as_ref().filter(|t| t.playing && t.duration > 0.0);
    match (mode, st.pill()) {
        (_, Pill::Timer) if st.timer.as_ref().is_some_and(|t| t.paused.is_some()) => None,
        (IslandMode::Tucked, Pill::Timer) => st.timer.as_ref().map(|t| Duration::from_secs_f32((t.total as f32 / 30.0).clamp(1.0, 30.0))),
        (_, Pill::Timer) => Some(Duration::from_secs(1)),
        (IslandMode::Full, Pill::Media) => song().map(|_| Duration::from_secs(1)),
        // The ring around the cover moves by about half a pixel.
        (IslandMode::Rest, Pill::Media) => song().map(|t| Duration::from_secs_f32((t.duration as f32 / 180.0).clamp(1.0, 10.0))),
        _ => None,
    }
}

/// How much wider and higher it is at rest than usual.
fn roomy(st: &State) -> (f32, f32) {
    match st.cfg.bar.island_size {
        Amount::Small => (0.55, 0.88),
        Amount::Normal => (1.0, 1.0),
        Amount::Large => (1.35, 1.14),
    }
}
pub fn height(st: &State, mode: IslandMode) -> f32 {
    match mode {
        IslandMode::Tucked => 10.0,
        IslandMode::Compact => 30.0,
        IslandMode::Rest => (42.0 * roomy(st).1).round(),
        IslandMode::Full => match st.pill() {
            Pill::Media => song_height(st) + others_height(st),
            Pill::Toast | Pill::Code | Pill::Shot => CARD,
            _ => LINE,
        },
    }
}
/// The open island around a song, without what else plays.
fn song_height(st: &State) -> f32 {
    if st.track.as_ref().is_some_and(|t| t.duration > 0.0) {
        PLAYER
    } else {
        CARD
    }
}

/// The capsule is black whatever the theme, so what is on it is light.
pub fn palette(c: Palette) -> Palette {
    Palette {
        dark: true,
        accent: on_black(c.accent),
        text: Color { r: 0.973, g: 0.980, b: 0.988, a: 1.0 },
        dim: Color { r: 0.886, g: 0.910, b: 0.941, a: 0.72 },
        faint: Color { r: 0.886, g: 0.910, b: 0.941, a: 0.48 },
        track: Color::WHITE.alpha(0.16),
        card: Color::WHITE.alpha(0.08),
        bad: Color { r: 0.973, g: 0.443, b: 0.443, a: 1.0 },
        glow: Color::WHITE.alpha(0.10),
        good: Color { r: 0.188, g: 0.820, b: 0.345, a: 1.0 },
        warn: Color { r: 1.0, g: 0.624, b: 0.039, a: 1.0 },
        ..c
    }
}
/// The hue of a cover, light enough to be seen on black.
pub fn on_black(c: Color) -> Color {
    if c.contrast(Color::BLACK) >= 4.5 {
        c
    } else {
        c.mix(Color::WHITE, 0.48)
    }
}

/// A song lights the island in the colour of its cover, from the side where that is.
pub fn song_light(ui: &Ui) {
    let st = ui.st;
    let mode = st.island_visual(ui.ctx.monitor);
    let playing = st.track.as_ref().is_some_and(|t| t.playing);
    if !playing || matches!(mode, IslandMode::Tucked | IslandMode::Compact) || st.pill() != Pill::Media {
        return;
    }
    let (a, col) = (ui.p.area(), on_black(music_color(st)));
    let round = super::radius(&What::Island(Island::Pill), a.h);
    let r = rect(a.x, a.y, (a.w * 0.8).max(a.h), a.h);
    ui.p.fill_gradient(r, round, &[(0.0, col.alpha(0.26)), (0.4, col.alpha(0.10)), (1.0, col.alpha(0.0))], true);
}

/// Where the picture of a screenshot sits in the open island.
pub fn shot_place(p: (f32, f32)) -> Rect {
    let h = CARD - 2.0 * PAD;
    rect(PAD, PAD, (h * p.0 / p.1.max(1.0)).clamp(h, 84.0).round(), h)
}

/// `room`: how wide it may be at rest. It gives up what is at its end for that, then its words.
pub(super) fn draw(f: &mut Flow, st: &State, monitor: isize, mode: IslandMode, room: Option<f32>) {
    f.c = palette(f.c);
    if let Some(ui) = &mut f.ui {
        ui.c = f.c;
    }
    let resting = matches!(mode, IslandMode::Rest | IslandMode::Compact);
    let natural = |mode: IslandMode| {
        let mut all = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: height(st, mode) };
        content(&mut all, st, monitor, mode, 0.0);
        all.x
    };
    // More than it needs, or less.
    let slack = match mode {
        IslandMode::Tucked => return tucked(f, st),
        _ if resting => room.map_or(0.0, |room| (room - natural(mode) - lights_w(st, mode)).min(0.0)),
        // Under the pointer it only ever grows, or it would slip away from it.
        _ if st.adaptive_island() && matches!(st.pill(), Pill::Idle | Pill::Media | Pill::Timer | Pill::Next(..) | Pill::Agents) => {
            (room.unwrap_or(f32::MAX).min(natural(IslandMode::Rest)) - natural(mode)).max(0.0)
        }
        _ => 0.0,
    };
    content(f, st, monitor, mode, slack);
    if lights(st) > 0 {
        let radius = light(mode);
        // Next to the song, not to the list below it.
        let h = if mode == IslandMode::Full && st.pill() == Pill::Media { song_height(st) } else { f.h };
        f.add(lights_w(st, mode), |ui, r| privacy(ui, st, r.right() - radius * 5.5, r.y + h / 2.0, radius));
    }
}
fn content(f: &mut Flow, st: &State, monitor: isize, mode: IslandMode, slack: f32) {
    let open = mode == IslandMode::Full;
    match st.pill() {
        Pill::Idle if open => idle_open(f, st, slack),
        Pill::Idle => idle(f, st, mode, slack),
        Pill::Media => match &st.track {
            Some(t) if open => music(f, st, t, slack),
            Some(t) => rest(f, st, mode, slack, song_row(f, st, mode, t)),
            None => {}
        },
        Pill::Timer => match &st.timer {
            Some(t) if open => timer(f, st, t, slack),
            Some(t) => rest(f, st, mode, slack, timer_row(f, t)),
            None => {}
        },
        Pill::Next(start, title) => next(f, st, mode, slack, start, title),
        Pill::Agents => agents(f, st, mode, slack),
        Pill::Toast => toast(f, st),
        Pill::Shot => shot(f, st),
        Pill::Code => code(f, st),
        Pill::Level(what) => level(f, st, monitor, what),
    }
}

// The lights that tell that something watches or listens.

fn lights(st: &State) -> u8 {
    u8::from(!st.in_use.camera.is_empty()) + u8::from(!st.in_use.microphone.is_empty())
}
fn light(mode: IslandMode) -> f32 {
    if mode == IslandMode::Compact {
        2.0
    } else {
        2.5
    }
}
/// The room they take.
fn lights_w(st: &State, mode: IslandMode) -> f32 {
    match lights(st) {
        0 => 0.0,
        n => light(mode) * (4.5 * f32::from(n) + 2.0),
    }
}
/// They keep their order and colour throughout a transition.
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
    let battery = low(st);
    let active = playing || st.timer.is_some() || lights(st) > 0 || battery.is_some();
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

// The pieces.

/// The battery, when it is worth a word.
fn low(st: &State) -> Option<smooth_platform::power::Battery> {
    st.battery.filter(|b| b.charging || b.percent <= 20)
}
/// A ring that fills `r`, for what runs. Returns the place inside.
fn ring(ui: &Ui, r: Rect, value: f32, col: Color) -> Rect {
    const WIDE: f32 = 2.0;
    ui.p.ring(r.cx(), r.cy(), (r.w - WIDE) / 2.0, WIDE, value, col, ui.c.track);
    r.inset(WIDE + 1.0, WIDE + 1.0)
}
/// A round ground in a colour with a sign on it.
fn sign(ui: &Ui, r: Rect, round: f32, glyph: char, col: Color) {
    ui.p.fill(r, round, col.alpha(0.20));
    ui.p.icon(glyph, r, (r.h * 0.44).round(), col);
}
/// The colour of the capsule, for what cuts into something else.
fn ground(ui: &Ui) -> Color {
    ui.st.islands.get(&ui.ctx.monitor).and_then(|i| i.tone).unwrap_or(Color::BLACK)
}
/// The cover, or the program that plays.
fn cover(ui: &Ui, st: &State, t: &Track, r: Rect, round: f32) {
    if let Some(s) = st.logo() {
        return super::brand::tile(ui, s, r, round);
    }
    match &st.cover {
        Some(k) => {
            ui.p.image(&k.1, r, round, 1.0);
            ui.p.stroke(r, round, 0.75, Color::WHITE.alpha(0.12));
        }
        None => {
            ui.p.fill(r, round, ui.c.track);
            let s = (r.h * 0.62).round();
            super::brand::player(ui, &t.app, st.service(), r.center(s, s));
        }
    }
}
/// How far a song is.
fn played(t: &Track) -> Option<f32> {
    (t.duration > 0.0).then(|| (t.now() / t.duration).clamp(0.0, 1.0) as f32)
}
/// A name and what is said about it, or the name alone, in the middle of the height.
fn words(ui: &Ui, r: Rect, name: &str, sub: &str, col: Color, size: f32) {
    if sub.is_empty() {
        return ui.text(name, r, size, 600, ui.c.text);
    }
    let top = r.cy() - WORDS / 2.0;
    ui.text(name, rect(r.x, top, r.w, 18.0), size, 600, ui.c.text);
    ui.text(sub, rect(r.x, top + 18.0, r.w, 16.0), size - (NAME - SUB), 400, col);
}
fn wide(f: &Flow, s: &str, size: f32, weight: u16) -> f32 {
    f.sh.measure(s, size, weight, None).0.ceil() + 2.0
}
/// Keys in a row on the right, each `KEY` wide.
struct Key<'a> {
    glyph: char,
    label: &'a str,
    act: Act,
    /// On a ground of its own.
    ground: bool,
}
fn keys(f: &mut Flow, all: Vec<Key>) {
    for (i, k) in all.into_iter().enumerate() {
        if i > 0 {
            f.gap(NEAR);
        }
        f.add(KEY, |ui, r| {
            let r = r.center(KEY, KEY);
            if k.ground {
                ui.p.fill(r, KEY / 2.0, ui.c.track);
            }
            ui.p.icon(k.glyph, r, 14.0, ui.c.text);
            ui.spot(r, k.label, KEY / 2.0, k.act);
        });
    }
}
/// The start of one open line: a disc in the round end of the capsule.
fn disc(f: &mut Flow, draw: impl FnOnce(&mut Ui, Rect)) {
    const D: f32 = 36.0;
    f.gap((LINE - D) / 2.0);
    f.add(D, |ui, r| draw(ui, r.center(D, D)));
    f.gap(11.0);
}
/// The start of a card: a square with the same margin on three sides.
fn square(f: &mut Flow, draw: impl FnOnce(&mut Ui, Rect)) {
    const S: f32 = CARD - 2.0 * PAD;
    f.gap(PAD);
    f.add(S, |ui, r| draw(ui, r.center(S, S)));
    f.gap(13.0);
}

// At rest: one line that gives way when there is little room.

/// What the island tells at its end, next to what it is about.
enum End<'a> {
    /// The song that plays while something else is on show.
    Song,
    Clock,
    Weather(f32, &'static str),
    Unread(usize),
    Limit(&'a Plan, Window),
}
/// The ones that matter most first. `clock`: the time is not there already.
fn ends(st: &State, clock: bool) -> Vec<End<'_>> {
    let mut v = vec![];
    if st.track.as_ref().is_some_and(|t| t.playing) && st.pill() != Pill::Media {
        v.push(End::Song);
    }
    if st.cfg.bar.island_clock {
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
/// What is left of Claude Code and Codex.
fn quotas(st: &State) -> Vec<(&Plan, Window)> {
    ["claude", "codex"].into_iter().filter_map(|id| on_bar(st).find(|(p, _)| st.cfg.bar.island_quota && p.id == id)).collect()
}
/// One of them, on a ground of its own: what plays, what time it is and who wrote are three different things.
fn end(f: &mut Flow, st: &State, e: &End) {
    let from = f.x + 6.0;
    f.x = from + if matches!(e, End::Song) { 0.0 } else { 10.0 };
    let mut size = Flow { ui: None, sh: f.sh, c: f.c, x: f.x, h: f.h };
    end_words(&mut size, st, e);
    let to = size.x + if matches!(e, End::Song) { 0.0 } else { 10.0 };
    if let Some(ui) = f.ui.as_mut().filter(|_| !matches!(e, End::Song)) {
        let r = rect(from, (f.h - BLOCK) / 2.0, to - from, BLOCK);
        ui.p.fill(r, BLOCK / 2.0, if matches!(e, End::Unread(_)) { ALERT } else { Color::WHITE.alpha(0.13) });
    }
    end_words(f, st, e);
    f.x = to;
}
fn end_words(f: &mut Flow, st: &State, e: &End) {
    let c = f.c;
    match e {
        End::Song => f.add(BLOCK, |ui, r| {
            if let Some(t) = &st.track {
                cover(ui, st, t, r.center(BLOCK, BLOCK), BLOCK / 2.0);
            }
        }),
        End::Clock => f.middle(&st.bar_clock(), &st.bar_clock_sample(), NAME, 600, c.text),
        End::Weather(t, sky) => {
            f.text(sky, 14.0, 400, c.text);
            f.gap(4.0);
            f.text(&degrees(st, *t), NAME, 600, c.text);
        }
        End::Unread(n) => {
            f.icon(g::BELL, 13.0, Color::WHITE);
            f.gap(4.0);
            f.middle(&n.to_string(), if *n > 9 { "88" } else { "8" }, NAME, 700, Color::WHITE);
        }
        End::Limit(p, w) => {
            const CLAUDE: Color = Color { r: 0.851, g: 0.467, b: 0.341, a: 1.0 };
            let v = w.used / 100.0;
            let shown = st.cfg.ai.shown(v);
            let own = if p.id == "claude" { CLAUDE } else { Color::WHITE.alpha(0.86) };
            let col = if v > 0.8 { load_color(&c, v) } else { own };
            f.add(22.0, |ui, r| super::bar::limit_ring(ui, st, p, r, (10.0, 2.0), (shown, col, load_track(&c, v))));
            f.gap(6.0);
            f.sized(&percent(shown), "88%", SUB, 600, c.text);
        }
    }
}
/// The black after the last of them, as much as above and below it; `usual` after words.
fn last(ends: &[End], usual: f32, h: f32) -> f32 {
    if ends.is_empty() {
        usual
    } else {
        (h - BLOCK) / 2.0
    }
}
/// Leave out the least important one. Returns the room that gives.
fn drop_last(f: &Flow, st: &State, ends: &mut Vec<End>, usual: f32) -> f32 {
    let was = last(ends, usual, f.h);
    let Some(e) = ends.pop() else { return 0.0 };
    let mut all = Flow { ui: None, sh: f.sh, c: f.c, x: 0.0, h: f.h };
    end(&mut all, st, &e);
    let air = if ends.is_empty() { AIR } else { 0.0 };
    all.x + air + was - last(ends, usual, f.h)
}

type Paint<'a> = Box<dyn FnOnce(&mut Ui, Rect) + 'a>;
/// One thing at rest.
struct Row<'a> {
    disc: Paint<'a>,
    name: String,
    /// Left out where there is only one line.
    sub: String,
    sub_col: Color,
    /// How wide the words would like to be.
    words: f32,
    /// A number that changes, and the widest it gets.
    figure: Option<(String, String, Color)>,
    /// The sound of a song, or that it waits.
    wave: Option<(bool, Color)>,
}
fn rest(f: &mut Flow, st: &State, mode: IslandMode, slack: f32, row: Row) {
    let small = mode == IslandMode::Compact;
    let c = f.c;
    let lead = f.h - 10.0;
    let size = if small { 12.0 } else { NAME };
    let mut ends = if small { vec![] } else { ends(st, true) };
    // What is at the end goes one by one, then the name gets shorter, and goes last.
    let mut left = row.words + slack;
    let tail = if small { 11.0 } else { 16.0 };
    while left < row.words.min(FEWEST) && !ends.is_empty() {
        left += drop_last(f, st, &mut ends, tail);
    }
    f.gap(5.0);
    f.add(lead, |ui, r| (row.disc)(ui, r.center(lead, lead)));
    f.gap(if small { 7.0 } else { 9.0 });
    if left >= row.words.min(FEWEST) {
        f.add(left.min(row.words), |ui, r| words(ui, r, &row.name, if small { "" } else { &row.sub }, row.sub_col, size));
        if row.figure.is_some() || row.wave.is_some() {
            f.gap(if small { 7.0 } else { 11.0 });
        }
    }
    if let Some((now, like, col)) = &row.figure {
        f.sized(now, like, size, 600, *col);
    }
    if let Some((playing, col)) = row.wave {
        let (w, h) = if small { (18.0, 12.0) } else { (24.0, 16.0) };
        f.add(w, |ui, r| {
            if playing {
                ui.out.wave = Some((r.center(w, h), col));
            } else {
                ui.p.icon(g::PAUSE, r, h - 3.0, c.dim);
            }
        });
    }
    if !ends.is_empty() {
        f.gap(AIR);
    }
    for e in &ends {
        end(f, st, e);
    }
    f.gap(last(&ends, tail, f.h));
}

fn song_row<'a>(f: &Flow, st: &'a State, mode: IslandMode, t: &'a Track) -> Row<'a> {
    let col = on_black(music_color(st));
    let small = mode == IslandMode::Compact;
    let other = st.others().first().map(|p| (p.app.clone(), st.service_of(p)));
    let (name, sub) = st.playing();
    let need = wide(f, &name, NAME, 600).max(wide(f, &sub, SUB, 400));
    let k = roomy(st).0;
    Row {
        disc: Box::new(move |ui, r| {
            let inside = match played(t).filter(|_| !small) {
                Some(v) => ring(ui, r, v, if t.playing { col } else { ui.c.dim }),
                None => r,
            };
            cover(ui, st, t, inside, inside.h / 2.0);
            if let Some((app, service)) = other.filter(|_| !small) {
                // Something else plays as well: its icon leans on the cover.
                let s = (r.h * 0.44).round();
                let b = rect(r.right() - s + 1.0, r.bottom() - s + 1.0, s, s);
                ui.p.circle(b.cx(), b.cy(), s / 2.0 + 1.5, ground(ui));
                super::brand::player(ui, &app, service, b);
            }
        }),
        name,
        sub,
        sub_col: f.c.dim,
        // In steps, so that it does not change its size with every song.
        words: if small { (88.0 * k).round() } else { ((need / 24.0).ceil() * 24.0).clamp(72.0, (192.0 * k).max(96.0)) },
        figure: None,
        wave: Some((t.playing, col)),
    }
}
fn timer_name(t: &Timer) -> &'static str {
    if t.paused.is_some() {
        tr("Paused")
    } else if t.focus {
        tr("Focus")
    } else {
        tr("Timer")
    }
}
/// What runs, in words, for screen readers.
pub(super) fn told(st: &State) -> String {
    match (st.pill(), &st.timer) {
        (Pill::Timer, Some(t)) => format!("{} {}", timer_name(t), countdown(t.left().as_secs_f32().ceil() as i64)),
        (Pill::Level(Level::Volume), _) => format!("{} {}", tr("Volume"), percent(if st.sound.muted { 0.0 } else { st.sound.volume })),
        _ => String::new(),
    }
}
fn timer_disc(ui: &Ui, r: Rect, t: &Timer) {
    let c = ui.c;
    let col = if t.paused.is_some() { c.dim } else { c.accent };
    let inside = ring(ui, r, t.left().as_secs_f32() / t.total.max(1) as f32, col);
    ui.p.icon(if t.focus { g::FOCUS } else { g::TIMER }, inside, (r.h * 0.38).round(), c.text);
}
fn timer_row<'a>(f: &Flow, t: &'a Timer) -> Row<'a> {
    let left = t.left().as_secs_f32().ceil() as i64;
    let name = timer_name(t);
    Row {
        disc: Box::new(move |ui, r| timer_disc(ui, r, t)),
        name: name.into(),
        sub: String::new(),
        sub_col: f.c.dim,
        words: wide(f, name, NAME, 600),
        figure: Some((countdown(left), countdown_like(t.total), if t.paused.is_some() { f.c.dim } else { f.c.accent })),
        wave: None,
    }
}

fn idle(f: &mut Flow, st: &State, mode: IslandMode, slack: f32) {
    let small = mode == IslandMode::Compact;
    let c = f.c;
    let mut ends = if small { vec![] } else { ends(st, false) };
    let mut slack = slack;
    let side = if small { 18.0 } else { 20.0 * roomy(st).0.max(0.8) };
    while slack < 0.0 && !ends.is_empty() {
        slack += drop_last(f, st, &mut ends, side);
    }
    let size = if small { 12.5 } else { (14.5 * roomy(st).1).min(16.0) };
    match low(st) {
        Some(b) => {
            let col = if b.charging { c.good } else { c.warn };
            let lead = f.h - 10.0;
            f.gap(5.0);
            f.add(lead, |ui, r| {
                let r = r.center(lead, lead);
                let inside = ring(ui, r, b.percent as f32 / 100.0, col);
                ui.p.icon(if b.charging { g::BOLT } else { battery_glyph(&b) }, inside, (r.h * 0.40).round(), col);
            });
            f.gap(if small { 6.0 } else { 9.0 });
            f.sized(&smooth_core::i18n::percent(b.percent), "88%", size - 1.0, 600, col);
            f.gap(if small { 8.0 } else { 14.0 });
        }
        None => f.gap(side),
    }
    f.middle(&st.bar_clock(), &st.bar_clock_sample(), size, 600, c.text);
    // The date goes when it gets tight.
    if !small && slack >= 0.0 {
        let d = st.today();
        f.gap(9.0);
        f.text(&format!("{} {}", weekday_short(d.weekday()), d.d), size - 1.0, 400, c.dim);
    }
    if !ends.is_empty() {
        f.gap(AIR);
    }
    for e in &ends {
        end(f, st, e);
    }
    f.gap(last(&ends, side, f.h));
}

// Open: the same with everything that can be done.

fn idle_open(f: &mut Flow, st: &State, slack: f32) {
    let c = f.c;
    disc(f, |ui, r| match (low(st), &st.weather) {
        (Some(b), _) => {
            let col = if b.charging { c.good } else { c.warn };
            let inside = ring(ui, r, b.percent as f32 / 100.0, col);
            ui.center(&b.percent.to_string(), inside, SUB, 600, col);
        }
        (None, Some(w)) => {
            ui.p.fill(r, r.h / 2.0, c.track);
            ui.center(sky_glyph(w.sky, w.day), r, 18.0, 400, c.text);
        }
        (None, None) => sign(ui, r, r.h / 2.0, g::CLOCK, c.accent),
    });
    let day = capital(&long_date(st.today()));
    let unread = if st.cfg.home.notifications { st.unread() } else { 0 };
    let mut told = vec![];
    if let Some(w) = &st.weather {
        told.push(degrees(st, w.temp));
    }
    let told = told.join("  ·  ");
    let w = wide(f, &day, NAME, 600).max(wide(f, &told, SUB, 400)).min(240.0) + slack;
    f.add(w, |ui, r| words(ui, r, &day, &told, c.dim, NAME));
    f.gap(18.0);
    f.sized(&st.bar_clock(), &st.bar_clock_sample(), FIGURE, 600, c.text);
    f.gap(14.0);
    keys(f, vec![Key { glyph: g::FOCUS, label: tr("Focus"), act: Act::Focus, ground: true }]);
    if unread > 0 {
        f.gap(NEAR);
        let n = unread.min(99).to_string();
        let w = f.sh.measure(&n, NAME, 700, None).0.ceil() + 40.0;
        f.add(w, |ui, r| {
            let r = r.center(w, KEY);
            ui.p.fill(r, KEY / 2.0, ALERT);
            ui.p.icon(g::BELL, rect(r.x + 11.0, r.y, 14.0, r.h), 14.0, Color::WHITE);
            ui.text(&n, rect(r.x + 29.0, r.y, r.w - 29.0, r.h), NAME, 700, Color::WHITE);
            ui.spot(r, tr("Notifications"), KEY / 2.0, Act::Notes).detail = n.clone();
        });
    }
    f.gap(9.0);
}

fn timer(f: &mut Flow, st: &State, t: &Timer, slack: f32) {
    let c = f.c;
    disc(f, |ui, r| timer_disc(ui, r, t));
    let left = t.left().as_secs_f32().ceil() as i64;
    f.sized(&countdown(left), &countdown_like(t.total), FIGURE, 600, c.text);
    f.gap(9.0);
    let name = timer_name(t);
    // As wide as the longest of them, so that the keys stay when one is pressed.
    let w = [tr("Paused"), if t.focus { tr("Focus") } else { tr("Timer") }].map(|s| wide(f, s, SUB, 400)).into_iter().fold(0.0, f32::max);
    // On the line of the figure, not in the middle of it.
    f.add(w + slack, |ui, r| ui.text(name, rect(r.x, r.y + 3.5, r.w, r.h), SUB, 400, c.dim));
    let all = ends(st, true);
    if !all.is_empty() {
        f.gap(AIR);
    }
    for e in &all {
        end(f, st, e);
    }
    f.gap(16.0);
    f.add(KEY, |ui, r| {
        let r = r.center(KEY, KEY);
        ui.p.fill(r, KEY / 2.0, c.track);
        ui.center("+1", r, NAME, 600, c.text);
        ui.spot(r, tr("One minute more"), KEY / 2.0, Act::TimerAdd(60));
    });
    f.gap(NEAR);
    let (glyph, label) = if t.paused.is_some() { (g::PLAY, tr("Resume")) } else { (g::PAUSE, tr("Pause")) };
    keys(f, vec![Key { glyph, label, act: Act::TimerPause, ground: true }, Key { glyph: g::CLOSE, label: tr("End"), act: Act::TimerStop, ground: true }]);
    f.gap(9.0);
}

fn next(f: &mut Flow, st: &State, mode: IslandMode, slack: f32, start: i64, title: String) {
    let c = f.c;
    let min = (start - st.now + 59) / 60;
    if mode != IslandMode::Full {
        let row = Row {
            disc: Box::new(move |ui, r| sign(ui, r, r.h / 2.0, g::CALENDAR, c.accent)),
            words: wide(f, &title, NAME, 600).min(if mode == IslandMode::Compact { 96.0 } else { 150.0 }),
            name: title,
            sub: String::new(),
            sub_col: c.dim,
            figure: Some(if min > 0 { (span(min * 60), span(59 * 60), c.accent) } else { (tr("now").into(), tr("now").into(), c.accent) }),
            wave: None,
        };
        return rest(f, st, mode, slack, row);
    }
    let when = if min > 0 { tr("in {}").replace("{}", &span(min * 60)) } else { tr("now").to_string() };
    disc(f, |ui, r| sign(ui, r, r.h / 2.0, g::CALENDAR, c.accent));
    let w = wide(f, &title, NAME, 600).min(250.0).max(wide(f, &when, SUB, 400)) + slack;
    f.add(w, |ui, r| words(ui, r, &title, &when, c.accent, NAME));
    after(f, st);
}

fn agents(f: &mut Flow, st: &State, mode: IslandMode, slack: f32) {
    let c = f.c;
    let list = st.busy_agents();
    let Some(first) = list.first() else { return };
    let waits = first.phase.waits();
    let n = list.len() as u64;
    let name = match n {
        1 => first.title.clone(),
        _ if waits => plural(n, "agent waits for you", "agents wait for you"),
        _ => plural(n, "agent at work", "agents at work"),
    };
    let sub = if n == 1 { doing(first.phase).to_string() } else { "T3 Code".into() };
    let col = if waits { c.warn } else { c.dim };
    let draw = move |ui: &mut Ui, r: Rect| {
        match st.t3() {
            Some(a) => {
                ui.p.fill(r, r.h / 2.0, c.track);
                let s = (r.h * 0.60).round();
                ui.picture(&IconRef::App(a.id.clone()), r.center(s, s));
            }
            None => sign(ui, r, r.h / 2.0, g::CODE, if waits { c.warn } else { c.accent }),
        }
        if waits {
            ui.p.stroke(r, r.h / 2.0, 2.0, c.warn);
        }
    };
    let need = wide(f, &name, NAME, 600).max(wide(f, &sub, SUB, 400));
    if mode != IslandMode::Full {
        let words = if mode == IslandMode::Compact { wide(f, &name, 12.0, 600).min(120.0) } else { need.min(170.0) };
        return rest(f, st, mode, slack, Row { disc: Box::new(draw), name, sub, sub_col: col, words, figure: None, wave: None });
    }
    disc(f, draw);
    f.add(need.min(260.0) + slack, |ui, r| words(ui, r, &name, &sub, col, NAME));
    after(f, st);
}
/// What else is worth knowing stays at the end when the island opens.
fn after(f: &mut Flow, st: &State) {
    let all = ends(st, true);
    if !all.is_empty() {
        f.gap(AIR);
    }
    for e in &all {
        end(f, st, e);
    }
    f.gap(last(&all, 20.0, f.h));
}

/// Who, what, and what to do with it.
fn toast(f: &mut Flow, st: &State) {
    let Some(Toast { note: n, also, .. }) = &st.toast else { return };
    let c = f.c;
    square(f, |ui, r| match smooth_core::color::Color::parse(&n.body) {
        _ if !n.aumid.is_empty() || n.face.is_some() => ui.sender(n, r.center(44.0, 44.0)),
        Some(picked) => ui.p.fill(r, ROUND, picked),
        None if n.app == smooth_core::APP => super::welcome::mark(ui, r.center(40.0, 40.0)),
        None => sign(ui, r, ROUND, g::BELL, c.accent),
    });
    let body = n.body.replace('\n', " · ");
    let (name, body) = match (n.title.is_empty(), body.is_empty()) {
        (true, _) => (n.app.clone(), body),
        (_, true) => (n.title.clone(), n.app.clone()),
        _ => (n.title.clone(), body),
    };
    // Whose it is, unless that is said already.
    let app = if name == n.app || body == n.app { "" } else { &n.app };
    let app_w = if app.is_empty() { 0.0 } else { wide(f, app, SUB, 400).min(110.0) };
    let name_w = wide(f, &name, NAME, 600) + if app_w > 0.0 { app_w + 14.0 } else { 0.0 };
    let w = name_w.max(wide(f, &body, 12.0, 400)).clamp(180.0, 340.0);
    f.add(w, |ui, r| {
        // Two lines of it, if it needs them.
        let high = ui.p.height(&body, 12.0, 400, w).min(33.0);
        let mut q = r.center(w, 18.0 + high);
        let mut top = q.cut_top(18.0);
        if app_w > 0.0 {
            ui.right(app, top.cut_right(app_w), SUB, 400, c.faint);
            top.cut_right(14.0);
        }
        ui.text(&name, top, NAME, 600, c.text);
        ui.para(&body, rect(q.x, q.y, q.w, high), 12.0, c.dim);
    });
    f.gap(14.0);
    // Those before it in the same conversation, and those still to come.
    let more = also.len() + st.waiting.len();
    if more > 0 {
        let text = format!("+{}", more.min(99));
        let w = (f.sh.measure(&text, NAME, 600, None).0.ceil() + 16.0).max(KEY);
        f.add(w, |ui, r| {
            let r = r.center(w, KEY);
            ui.p.fill(r, KEY / 2.0, c.track);
            ui.center(&text, r, NAME, 600, c.text);
            ui.spot(r, tr("Notifications"), KEY / 2.0, Act::Notes).detail = text.clone();
        });
        f.gap(NEAR);
    }
    keys(f, vec![Key { glyph: g::CLOSE, label: tr("Dismiss"), act: Act::NoteDismiss(n.id), ground: true }]);
    f.gap(PAD + 2.0);
}

fn code(f: &mut Flow, st: &State) {
    let Some(k) = &st.code else { return };
    let c = f.c;
    let tint = if k.copied { c.good } else { c.accent };
    square(f, |ui, r| sign(ui, r, ROUND, if k.copied { g::CHECK } else { g::KEY }, tint));
    let digits = spaced(&k.digits);
    let from = tr("Code from {}").replace("{}", &k.from);
    let w = wide(f, &digits, FIGURE, 600).max(wide(f, &from, SUB, 400).min(190.0));
    f.add(w, |ui, r| {
        let top = (r.h - 42.0) / 2.0;
        ui.text(&from, rect(r.x, top, r.w, 16.0), SUB, 400, c.dim);
        ui.text(&digits, rect(r.x, top + 16.0, r.w, 26.0), FIGURE, 600, c.text);
    });
    f.gap(18.0);
    let label = if k.copied { tr("Copied") } else { tr("Copy") };
    // As wide as the longer word, so that a click changes nothing but the colour.
    let w = [tr("Copied"), tr("Copy")].map(|l| wide(f, l, NAME, 600)).into_iter().fold(0.0, f32::max) + 28.0;
    f.add(w, |ui, r| {
        let r = r.center(w, KEY);
        ui.p.fill(r, KEY / 2.0, if k.copied { tint.alpha(0.20) } else { Color::WHITE });
        ui.center(label, r, NAME, 600, if k.copied { tint } else { Color::BLACK });
        ui.spot(r, label, KEY / 2.0, Act::CopyCode);
    });
    f.gap(PAD + 4.0);
}

fn shot(f: &mut Flow, st: &State) {
    let Some((shot, item)) = st.shot.and_then(|s| Some((s, st.stash.get(s.id)?))) else { return };
    let Some(size) = item.picture else { return };
    let c = f.c;
    let place = shot_place((size.w as f32, size.h as f32));
    f.gap(place.x);
    f.add(place.w, |ui, r| {
        let r = r.center(place.w, place.h);
        match item.face().and_then(|p| st.icon(&format!("{}{p}", crate::icons::BIG))) {
            Some(b) if !shot.away => {
                ui.p.image(&b, r, ROUND, 1.0);
                ui.p.stroke(r, ROUND, 1.0, Color::WHITE.alpha(0.14));
            }
            // Its place, until it is there.
            _ => ui.p.fill(r, ROUND, c.track),
        }
    });
    f.gap(13.0);
    let (title, sub) = (tr("Screenshot"), tr("Drag it anywhere"));
    let w = wide(f, title, NAME, 600).max(wide(f, sub, SUB, 400));
    f.add(w, |ui, r| words(ui, r, title, sub, c.dim, NAME));
    f.gap(16.0);
    let mut all = vec![];
    if let Some(p) = item.face() {
        all.push(Key { glyph: g::EDIT, label: tr("Draw on it"), act: Act::Edit(p.to_string()), ground: true });
    }
    all.push(Key { glyph: g::COPY, label: tr("Only copy"), act: Act::StashCopy(item.id), ground: true });
    all.push(Key { glyph: g::DELETE, label: tr("Delete"), act: Act::StashDelete(item.id), ground: true });
    keys(f, all);
    f.gap(PAD + 2.0);
}

/// The sign of a level, its value, and whether it can be set here.
fn level_of(st: &State, monitor: isize, what: Level) -> (char, f32, Option<Slide>) {
    match what {
        Level::Volume => (volume_glyph(st), if st.sound.muted { 0.0 } else { st.sound.volume }, Some(Slide::Volume)),
        Level::Brightness => {
            let (v, can) = st.light_on(monitor);
            (g::SUN, v, can.then_some(Slide::Brightness(monitor)))
        }
    }
}
fn level_label(what: Level) -> &'static str {
    match what {
        Level::Volume => tr("Volume"),
        Level::Brightness => tr("Brightness"),
    }
}
/// A line that is filled up to `v` and can be taken. The filled part glides there.
fn slider(ui: &mut Ui, r: Rect, v: f32, col: Color, what: Level, slide: Option<Slide>) {
    const THICK: f32 = 6.0;
    let bar = r.center(r.w, THICK);
    ui.p.fill(bar, THICK / 2.0, ui.c.track);
    let fill = rect(bar.x, bar.y, if v > 0.0 { (bar.w * v.min(1.0)).max(THICK) } else { 0.0 }, bar.h);
    ui.out.glides.push(Glide { key: format!("level {what:?}"), within: bar, r: fill, q: THICK / 2.0, col, under: false });
    if let Some(slide) = slide {
        let s = ui.spot(r.center(r.w, 26.0), level_label(what), 0.0, Act::Slide(slide));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
        s.detail = percent(v);
    }
}
fn level(f: &mut Flow, st: &State, monitor: isize, what: Level) {
    let c = f.c;
    let (glyph, v, slide) = level_of(st, monitor, what);
    let muted = what == Level::Volume && st.sound.muted;
    let col = if muted { c.bad } else { c.text };
    disc(f, |ui, r| {
        ui.p.fill(r, r.h / 2.0, if muted { c.bad.alpha(0.22) } else { c.track });
        ui.p.icon(glyph, r, 16.0, col);
        if what == Level::Volume {
            ui.spot(r, if muted { tr("Unmute") } else { tr("Mute") }, r.h / 2.0, Act::Mute);
        }
    });
    // As long as makes the whole about as wide as what it takes the place of.
    f.add(216.0, |ui, r| slider(ui, r, v, if what == Level::Volume && v > 0.85 { c.warn } else { c.text }, what, slide));
    f.gap(12.0);
    let like = percent(1.0);
    let w = wide(f, &like, NAME, 600);
    f.add(w, |ui, r| ui.right(&percent(v), r, NAME, 600, c.text));
    f.gap(20.0);
}

/// The open island with a song: what it is, the keys, and the whole length of it to pick a place on.
fn music(f: &mut Flow, st: &State, t: &Track, slack: f32) {
    let c = f.c;
    let mc = on_black(music_color(st));
    let timed = t.duration > 0.0;
    let high = song_height(st);
    let art = high - 2.0 * PAD;
    let more = others_height(st) > 0.0;
    f.gap(PAD);
    f.add(art, |ui, r| {
        let r = rect(r.x, r.y + PAD, art, art);
        cover(ui, st, t, r, ROUND);
        if st.cover.is_some() && st.logo().is_none() && timed {
            // Which program it is, on the corner of the cover.
            let b = rect(r.right() - 19.0, r.bottom() - 19.0, 22.0, 22.0);
            ui.p.circle(b.cx(), b.cy(), 11.0, ground(ui));
            super::brand::player(ui, &t.app, st.service(), b.center(18.0, 18.0));
        }
    });
    f.gap(14.0);
    let (name, sub) = st.playing();
    let need = wide(f, &name, NAME, 600).max(wide(f, &sub, SUB, 400));
    // Similar titles get the same width, so that the keys remain in place between songs.
    let words = ((need / 32.0).ceil() * 32.0).clamp(160.0, 224.0) + slack;
    let all = 3.0 * KEY + 2.0 * NEAR;
    // Below the lights there is room again.
    let beside = lights_w(st, IslandMode::Full);
    f.add(words + 12.0 + all, |ui, r| {
        if more {
            players(ui, rect(r.x - art - 14.0, r.y + high - 2.0, r.w + art + 14.0 + beside, r.h - high));
        }
        let mut top = if timed { rect(r.x, r.y + PAD + 1.0, r.w, WORDS) } else { rect(r.x, r.y, r.w, high).center(r.w, WORDS) };
        song(ui, st, (&name, &sub), rect(top.x, top.y + 1.0, words, 32.0));
        let mut row = top.cut_right(all);
        // Their places stay, also when a player cannot skip.
        let [prev, play, next] = [0, 1, 2].map(|i| {
            let k = row.cut_left(KEY).center(KEY, KEY);
            if i < 2 {
                row.cut_left(NEAR);
            }
            k
        });
        for (can, r, glyph, label, cmd) in [(t.can_prev, prev, g::PREV, tr("Previous"), Cmd::Prev), (t.can_next, next, g::NEXT, tr("Next"), Cmd::Next)] {
            if can {
                ui.p.icon(glyph, r, 14.0, c.text);
                ui.spot(r, label, KEY / 2.0, Act::Media(cmd));
            }
        }
        let (glyph, label) = if t.playing { (g::PAUSE, tr("Pause")) } else { (g::PLAY, tr("Play")) };
        ui.p.fill(play, KEY / 2.0, mc.mix(Color::WHITE, 0.82));
        ui.p.icon(glyph, play, 13.0, Color::BLACK);
        ui.spot(play, label, KEY / 2.0, Act::Media(Cmd::Toggle));
        if timed {
            let line = rect(r.x, r.y + high - PAD - 24.0, r.w + beside, 24.0);
            match st.level_inside() {
                Some(what) => level_line(ui, what, line),
                None => seek(ui, t, line, mc),
            }
        }
    });
    f.gap(PAD);
}
/// A level that is changed over the open song, in the place of the line of the song.
fn level_line(ui: &mut Ui, what: Level, mut r: Rect) {
    let (glyph, v, slide) = level_of(ui.st, ui.ctx.monitor, what);
    let c = ui.c;
    let quiet = what == Level::Volume && ui.st.sound.muted;
    ui.p.icon(glyph, r.cut_left(18.0), 14.0, if quiet { c.bad } else { c.text });
    let w = ui.p.measure(&percent(1.0), SUB, 600).ceil() + 2.0;
    ui.right(&percent(v), r.cut_right(w), SUB, 600, c.text);
    slider(ui, r.inset(9.0, 0.0), v, if what == Level::Volume && v > 0.85 { c.warn } else { c.text }, what, slide);
}
/// Where the song is, how long it is, and in between a line that can be taken.
fn seek(ui: &mut Ui, t: &Track, mut r: Rect, tint: Color) {
    let c = ui.c;
    let long = countdown(t.duration as i64);
    let w = ui.p.measure(&countdown_like(t.duration as i64), SUB, 400).ceil() + 2.0;
    let now = t.now().clamp(0.0, t.duration);
    ui.text(&countdown(now as i64), r.cut_left(w), SUB, 400, c.dim);
    ui.right(&long, r.cut_right(w), SUB, 400, c.dim);
    let line = r.inset(9.0, 0.0);
    let v = (now / t.duration) as f32;
    let bar = line.center(line.w, 4.0);
    ui.p.fill(bar, 2.0, c.track);
    ui.p.fill(rect(bar.x, bar.y, (bar.w * v).max(4.0), bar.h), 2.0, tint);
    if t.can_seek {
        ui.p.circle(bar.x + bar.w * v, bar.cy(), 5.0, Color::WHITE);
        // As high as a line can be before it counts as a thick slider.
        let s = ui.spot(line.center(line.w, 26.0), tr("Position"), 0.0, Act::Slide(Slide::Seek));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
        s.detail = countdown(now as i64);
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
    let (st, c) = (ui.st, ui.c);
    for p in st.others() {
        let r = a.cut_top(PLAYER_H).inset(0.0, 2.0);
        let name = st.service_of(p).map_or_else(|| st.player_name(&p.app), |s| s.name.into());
        ui.p.fill(r, 14.0, c.card);
        ui.spot(r, &format!("{}: {name}", tr("Show")), 14.0, Act::Media(Cmd::Follow(p.key))).detail = p.title.clone();
        let mut q = r.inset(7.0, 0.0);
        let service = st.service_of(p);
        super::brand::player(ui, &p.app, service, q.cut_left(22.0).center(22.0, 22.0));
        q.cut_left(9.0);
        if p.can_play_pause {
            // The same margin on its three sides.
            let k = rect(r.right() - 32.0, r.y + 4.0, 28.0, 28.0);
            q.cut_right(25.0);
            let (glyph, label, b) = if p.playing { (g::PAUSE, tr("Pause"), Button::Pause) } else { (g::PLAY, tr("Play"), Button::Play) };
            ui.icon_button(k, glyph, label, Act::Media(Cmd::Preview(p.key, b))).detail = name.clone();
            q.cut_right(6.0);
        }
        let w = (ui.p.measure(&name, SUB, 400).ceil() + 2.0).min(q.w * 0.4);
        ui.right(&name, q.cut_right(w), SUB, 400, c.dim);
        q.cut_right(10.0);
        ui.text(&p.title, q, NAME, 600, if p.playing { c.text } else { c.dim });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::views::bar;
    use smooth_core::agents::{Agent, Phase};
    use std::time::Instant;

    fn state() -> State {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        st.cfg.bar.dynamic_island = true;
        st.cfg.bar.adaptive_island = true;
        st.now = 1_798_000_000;
        st
    }
    fn track(title: &str) -> Track {
        Track {
            app: "Player".into(),
            title: title.into(),
            artist: "Somebody".into(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 123.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        }
    }
    /// All that can be there at rest, with something else at its end and without.
    fn all() -> Vec<(&'static str, State)> {
        let mut v = vec![];
        for busy in [false, true] {
            let new = || {
                let mut st = state();
                if busy {
                    st.in_use.microphone.push("Meeting".into());
                    st.cfg.bar.island_size = Amount::Large;
                } else {
                    st.cfg.bar.island_clock = false;
                }
                st
            };
            v.push(("idle", new()));
            for title in ["Up", "A much longer title of a song that never ends"] {
                let mut st = new();
                st.track = Some(track(title));
                v.push(("song", st));
            }
            let mut st = new();
            st.track = Some(track("Up"));
            st.timer = Some(Timer { total: 5400, ends: Instant::now() + Duration::from_secs(4000), paused: None, focus: true });
            v.push(("timer", st));
            let mut st = new();
            st.own.push(smooth_core::store::OwnEvent { start: st.now + 720, title: "Design review with everybody".into() });
            v.push(("next", st));
            let mut st = new();
            st.agents = Some(vec![Agent { id: "1".into(), title: "Dark theme".into(), project: String::new(), run: String::new(), phase: Phase::Question }]);
            v.push(("agent", st));
        }
        v
    }
    fn ctx() -> Ctx {
        Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 }
    }

    #[test]
    fn it_never_slips_away_from_the_pointer_when_it_opens() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        for (what, st) in all() {
            let [rest, full] = [IslandMode::Rest, IslandMode::Full].map(|m| bar::pill_size(&st, &sh, ctx(), m, None));
            assert!(full.0 >= rest.0 && full.1 > rest.1, "{what}: {rest:?} to {full:?}");
        }
    }
    #[test]
    fn it_gives_way_to_what_is_around_it() {
        let sh = smooth_compose::Gfx::fonts().unwrap();
        for (what, st) in all() {
            for mode in [IslandMode::Rest, IslandMode::Compact] {
                let size = |room| bar::pill_size(&st, &sh, ctx(), mode, room).0;
                let (most, least) = (size(None), size(Some(0.0)));
                assert!(least <= most && least < 190.0, "{what} {mode:?}: {least} of {most}");
                let mut was = most;
                for room in (least as i32..most as i32).rev().step_by(7) {
                    let w = size(Some(room as f32));
                    assert!(w <= room as f32 + 1.0 && w <= was + 1.0, "{what} {mode:?}: {w} in {room}");
                    was = w;
                }
            }
        }
    }
    #[test]
    fn a_song_at_rest_moves_its_ring_only_as_often_as_it_shows() {
        let mut st = state();
        st.track = Some(track("Up"));
        assert_eq!(beat(&st, IslandMode::Full), Some(Duration::from_secs(1)));
        assert_eq!(beat(&st, IslandMode::Compact), None);
        st.track.as_mut().unwrap().duration = 720.0;
        assert_eq!(beat(&st, IslandMode::Rest), Some(Duration::from_secs(4)));
        st.track.as_mut().unwrap().playing = false;
        assert_eq!(beat(&st, IslandMode::Rest), None);
        // A paused timer stands still too.
        st.timer = Some(Timer { total: 60, ends: Instant::now(), paused: Some(Duration::from_secs(30)), focus: false });
        assert!([IslandMode::Full, IslandMode::Rest, IslandMode::Compact, IslandMode::Tucked].into_iter().all(|m| beat(&st, m).is_none()));
    }
}
