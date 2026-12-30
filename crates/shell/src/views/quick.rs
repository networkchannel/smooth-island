//! Quick settings: what the status island grows into.
use super::bar::{battery_glyph, net_glyph, percent, volume_glyph};
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};
use smooth_platform::power::Mode;
use std::rc::Rc;

const W: f32 = 384.0;
const PAD: f32 = 16.0;
const TRAY_COLS: usize = 8;
/// Between the edge of a card and what is in it.
const BOX: f32 = 10.0;
/// The card with the small switches, or the volume of each app.
const TILES: f32 = 2.0 * 68.0 + 4.0 + BOX * 2.0;

fn tray(st: &State) -> Vec<usize> {
    st.tray.iter().enumerate().filter(|(_, i)| i.available()).map(|(i, _)| i).collect()
}

fn tray_label(st: &State, i: usize) -> String {
    let tip = &st.tray[i].tip;
    if tip.is_empty() {
        tr("App in the background").to_string()
    } else {
        tip.replace(['\r', '\n'], " ")
    }
}

pub(super) fn toggle_pin(key: String) -> Act {
    Act::Set(Rc::new(move |cfg| cfg.bar.toggle_tray_pin(&key)))
}

pub(super) fn tray_icon(ui: &mut Ui, i: usize, q: Rect) {
    let tip = tray_label(ui.st, i);
    let s = ui.spot(q, &tip, 11.0, Act::Tray(i));
    s.alt = Act::TrayMenu(i);
    s.tip = Some(tip);
    ui.picture(&IconRef::File(format!("tray:{i}")), q.center(16.0, 16.0));
}
fn brightness(st: &State, ctx: Ctx) -> Option<&smooth_platform::power::Screen> {
    st.screens.iter().find(|s| s.monitor == ctx.monitor)
}

#[test]
fn brightness_never_controls_a_different_screen() {
    let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
    let mut st = State::new(Default::default(), look);
    let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
    st.screens.push(smooth_platform::power::Screen { monitor: 2, level: 0.5 });
    assert!(brightness(&st, ctx).is_none());
    st.screens.push(smooth_platform::power::Screen { monitor: 1, level: 0.3 });
    assert_eq!(brightness(&st, ctx).unwrap().level, 0.3);
}

pub fn size(st: &State, ctx: Ctx, q: Quick) -> (f32, f32) {
    let h = match q {
        Quick::Main => {
            let sliders = 1.0 + brightness(st, ctx).is_some() as u8 as f32;
            let n = (tray(st).len() + 1).div_ceil(TRAY_COLS) as f32;
            PAD * 2.0 + 2.0 * 62.0 + 8.0 + GAP + (BOX * 2.0 + sliders * 48.0 - 10.0) + GAP + TILES + GAP + (BOX * 2.0 + 32.0 + n * 42.0) + 8.0 + 36.0
        }
        Quick::Wifi | Quick::Bluetooth => 440.0,
        Quick::Tray => (PAD * 2.0 + 48.0 + tray(st).len().max(1) as f32 * 46.0).min(500.0),
        Quick::Sound => (PAD * 2.0 + 48.0 + sound_height(st)).min(620.0),
        Quick::Power => PAD * 2.0 + 48.0 + power_height(st),
        Quick::Smooth => PAD * 2.0 + 48.0 + 84.0 + 3.0 * 52.0 + 16.0 + 36.0 + 8.0 + 36.0,
    };
    (W, h.min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui, q: Quick) {
    let a = ui.p.area().inset(PAD, PAD);
    match q {
        Quick::Main => main(ui, a),
        Quick::Tray => {
            let mut a = a;
            head(ui, &mut a, tr("Show on the bar"), None);
            let n = tray(ui.st).len();
            if n == 0 {
                ui.center(tr("No tray icons"), a, 13.0, 400, ui.c.dim);
            } else {
                ui.out.body = Some((a, n as f32 * 46.0));
            }
        }
        Quick::Wifi => wifi(ui, a),
        Quick::Bluetooth => bluetooth(ui, a),
        Quick::Sound => {
            let mut a = a;
            head(ui, &mut a, tr("Sound"), None);
            let st = ui.st;
            ui.out.body = Some((a, sound_height(st)));
        }
        Quick::Power => power(ui, a),
        Quick::Smooth => smooth_panel(ui, a),
    }
}

fn head(ui: &mut Ui, a: &mut Rect, title: &str, switch: Option<(bool, Act)>) {
    let mut h = a.cut_top(36.0);
    a.cut_top(12.0);
    ui.round_button(h.cut_left(34.0).center(32.0, 32.0), g::BACK, tr("Back"), Act::Open(What::Quick(Quick::Main)));
    h.cut_left(8.0);
    if let Some((on, act)) = switch {
        ui.toggle(h.cut_right(46.0), 0.0, 12.0, on, title, act);
    }
    ui.text(title, h, 15.0, 600, ui.c.text);
}

/// A wide tile: the left part switches, the arrow leads further.
#[allow(clippy::too_many_arguments)]
fn wide(ui: &mut Ui, r: Rect, glyph: char, title: &str, sub: &str, on: bool, act: Act, more: Option<Act>) {
    let c = ui.c;
    if on {
        ui.p.fill_gradient(r, CARD, &[(0.0, c.accent.alpha(0.38)), (1.0, c.accent.alpha(0.18))], false);
        ui.rim(r, CARD, 1.4);
    } else {
        ui.card(r);
    }
    let s = ui.spot(r, &format!("{title}: {sub}"), CARD, act);
    s.role = Role::Toggle(on);
    let mut a = r.inset(11.0, 0.0);
    let i = a.cut_left(36.0).center(36.0, 36.0);
    if on {
        ui.glossy(i, 18.0);
    } else {
        ui.p.fill(i, 18.0, c.track);
        ui.rim(i, 18.0, 0.7);
    }
    ui.p.icon(glyph, i, 16.0, if on { c.on_accent } else { c.text });
    a.cut_left(10.0);
    if let Some(m) = more {
        let b = a.cut_right(22.0);
        ui.p.icon(g::RIGHT, b, 11.0, c.dim);
        ui.spot(rect(b.x - 6.0, r.y, r.right() - b.x + 6.0, r.h), &format!("{title}: {}", tr("more")), CARD, m);
    }
    ui.text(title, rect(a.x, a.cy() - 18.0, a.w, 18.0), 13.0, 600, c.text);
    ui.text(sub, rect(a.x, a.cy() + 1.0, a.w, 16.0), 11.5, 400, c.dim);
}

fn small(ui: &mut Ui, r: Rect, glyph: char, label: &str, on: Option<bool>, act: Act) {
    let c = ui.c;
    let lit = on == Some(true);
    let round = rect(r.cx() - 19.0, r.y + 5.0, 38.0, 38.0);
    if lit {
        ui.glossy(round, 13.0);
    } else {
        ui.p.fill(round, 13.0, c.track);
        ui.rim(round, 13.0, 0.7);
    }
    ui.p.icon(glyph, round, 17.0, if lit { c.on_accent } else { c.text });
    ui.center(label, rect(r.x + 1.0, r.bottom() - 21.0, r.w - 2.0, 16.0), 10.8, if lit { 600 } else { 400 }, if lit { c.text } else { c.dim });
    let s = ui.spot(r, label, 15.0, act);
    if let Some(v) = on {
        s.role = Role::Toggle(v);
    }
}

pub fn mode_name(m: Mode) -> &'static str {
    match m {
        Mode::Efficiency => tr("Efficiency"),
        Mode::Balanced => tr("Balanced"),
        Mode::Performance => tr("Performance"),
    }
}

/// Keep the full drag range. Draw the same label in two inks where the fill
/// crosses the digits so the percentage stays readable at either end.
fn level_text(ui: &mut Ui, r: Rect, level: f32, fill: f32) {
    if !ui.st.cfg.look.slider_values {
        return;
    }
    let value = percent(level.clamp(0., 1.));
    let label = r.inset(14., 0.);
    let edge = r.x + r.h + (r.w - r.h) * fill.clamp(0., 1.);
    let start = label.right() - ui.p.measure(&value, 12.5, 600).ceil() - 1.;
    if edge < start || edge >= label.right() + 1. {
        ui.right(&value, label, 12.5, 600, if edge < start { ui.c.text } else { ui.c.on_accent });
        return;
    }
    let mut area = r;
    let filled = area.cut_left(edge - r.x);
    for (clip, ink) in [(filled, ui.c.on_accent), (area, ui.c.text)] {
        ui.p.clip(clip);
        ui.right(&value, label, 12.5, 600, ink);
        ui.p.unclip();
    }
}

fn main(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let n = &st.net;
    let row = a.cut_top(62.0).columns(2, 8.0);
    let name = if n.name.is_empty() { tr("Not connected") } else { &n.name };
    match n.wifi {
        Some(on) if n.wireless || n.name.is_empty() => {
            wide(ui, row[0], if on { net_glyph(st) } else { g::WIFI[0] }, "Wi-Fi", if on { name } else { tr("Off") }, on, Act::Wifi(!on), Some(Act::Open(What::Quick(Quick::Wifi))))
        }
        w => wide(
            ui,
            row[0],
            net_glyph(st),
            tr("Network"),
            name,
            n.online,
            if w.is_some() { Act::Open(What::Quick(Quick::Wifi)) } else { Act::Url("ms-settings:network".into()) },
            w.map(|_| Act::Open(What::Quick(Quick::Wifi))),
        ),
    }
    let bt = n.bluetooth.unwrap_or(false);
    let sub = match n.devices.iter().find(|d| d.connected) {
        _ if n.bluetooth.is_none() => tr("Not available"),
        _ if !bt => tr("Off"),
        Some(d) => &d.name,
        None => tr("On"),
    };
    wide(ui, row[1], g::BLUETOOTH, "Bluetooth", sub, bt, Act::Bluetooth(!bt), n.bluetooth.map(|_| Act::Open(What::Quick(Quick::Bluetooth))));
    a.cut_top(8.0);
    let row = a.cut_top(62.0).columns(2, 8.0);
    let out = st.sound.devices.iter().find(|d| d.id == st.sound.device);
    wide(
        ui,
        row[0],
        if out.is_some_and(|d| d.headphones) { g::HEADPHONES } else { g::SPEAKER },
        tr("Sound"),
        out.map_or(tr("No output"), |d| &d.name),
        !st.sound.muted && out.is_some(),
        Act::Mute,
        Some(Act::Open(What::Quick(Quick::Sound))),
    );
    let plan = st.mode.map(mode_name).or(st.plans.iter().find(|p| p.active).map(|p| p.name.as_str())).unwrap_or("");
    let saver = st.battery.is_some_and(|b| b.saver);
    let special = saver || st.mode.is_some_and(|m| m != Mode::Balanced);
    wide(ui, row[1], if saver { g::LEAF } else { mode_glyph(st.mode) }, tr("Power"), plan, special, Act::Open(What::Quick(Quick::Power)), Some(Act::Open(What::Quick(Quick::Power))));
    a.cut_top(GAP);
    let screen = brightness(st, ui.ctx);
    let all = a.cut_top(BOX * 2.0 + 38.0 + if screen.is_some() { 48.0 } else { 0.0 });
    a.cut_top(GAP);
    ui.card(all);
    let mut levels = all.inset(BOX, BOX);
    if let Some(s) = screen {
        let light = levels.cut_top(38.0);
        ui.slider(light, s.level, Some(g::SUN), tr("Brightness"), Slide::Brightness(s.monitor));
        level_text(ui, light, s.level, s.level);
        levels.cut_top(10.0);
    }
    let mut volume = levels.cut_top(38.0);
    let button = volume.cut_right(38.0);
    volume.cut_right(6.0);
    let audible = if st.sound.muted { 0.0 } else { st.sound.volume };
    ui.slider(volume, audible, Some(volume_glyph(st)), tr("Volume"), Slide::Volume);
    level_text(ui, volume, st.sound.volume, audible);

    let label = tr("Volume mixer");
    let toggle = ui.icon_button(button, if st.mixer { g::UP } else { g::DOWN }, label, Act::Mixer);
    toggle.role = Role::Toggle(st.mixer);
    toggle.tip = Some(label.into());

    // Use the tile area so the volume control and the tray stay under the pointer.
    let all = a.cut_top(TILES);
    a.cut_top(GAP);
    ui.card(all);
    let mut tiles = all.inset(BOX, BOX);
    if st.mixer {
        ui.text(label, tiles.cut_top(26.0).inset(4.0, 0.0), 12.5, 600, c.dim);
        ui.out.body = Some((tiles, session_height(st)));
    } else {
        shortcuts(ui, tiles);
    }
    let icons = tray(st);
    let all = a.cut_top(BOX * 2.0 + 32.0 + (icons.len() + 1).div_ceil(TRAY_COLS) as f32 * 42.0);
    ui.card(all);
    let mut apps = all.inset(BOX, BOX);
    let mut heading = apps.cut_top(28.0).inset(4.0, 0.0);
    apps.cut_top(4.0);
    if !icons.is_empty() {
        let label = tr("Pin icons");
        let width = ui.p.measure(label, 13.0, 600) + 40.0;
        ui.button(heading.cut_right(width), Some(g::PIN), label, Kind::Normal, Act::Open(What::Quick(Quick::Tray)));
        heading.cut_right(6.0);
    }
    let smooth_label = "Smooth";
    let sw = ui.p.measure(smooth_label, 12.5, 600) + 28.0;
    ui.button(heading.cut_right(sw), None, smooth_label, if st.cfg.general.persistence { Kind::Primary } else { Kind::Normal }, Act::Open(What::Quick(Quick::Smooth)));
    ui.text(tr("In the background"), heading, 12.5, 600, c.dim);
    let mut entries: Vec<Option<usize>> = Vec::with_capacity(icons.len() + 1);
    entries.push(None);
    entries.extend(icons.into_iter().map(Some));
    for row in entries.chunks(TRAY_COLS) {
        for (entry, r) in row.iter().zip(apps.cut_top(42.0).columns(TRAY_COLS, 0.0)) {
            let q = r.center(38.0, 38.0);
            match entry {
                None => {
                    let on = st.cfg.general.persistence;
                    let s = ui.spot(q, "Smooth", 11.0, Act::Open(What::Quick(Quick::Smooth)));
                    s.alt = Act::Open(What::Menu(Menu::Bar));
                    s.tip = Some(format!("Smooth · {}", if on { tr("Persistence mode") } else { tr("Off") }));
                    ui.p.fill(q, 11.0, if on { c.accent.alpha(0.22) } else { c.card });
                    ui.p.icon(g::SETTINGS, q, 16.0, if on { c.accent } else { c.dim });
                    ui.p.circle(q.right() - 7.0, q.bottom() - 7.0, 3.2, if on { c.good } else { c.faint });
                }
                Some(i) => tray_icon(ui, *i, q),
            }
        }
    }
    a.cut_top(8.0);
    let mut foot = a.cut_top(36.0);
    ui.round_button(foot.cut_right(40.0).center(34.0, 34.0), g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power)));
    ui.round_button(foot.cut_right(40.0).center(34.0, 34.0), g::SETTINGS, tr("Settings"), Act::Open(What::Settings(Page::General)));
    ui.round_button(foot.cut_right(40.0).center(34.0, 34.0), g::LOCK, tr("Lock"), Act::Session(Session::Lock));
    if let Some(quiet) = st.sound.mic {
        let r = foot.cut_right(40.0).center(34.0, 34.0);
        if quiet {
            ui.p.fill(r, 17.0, c.bad.alpha(0.55));
        }
        ui.round_button(r, if quiet { g::MIC_OFF } else { g::MIC }, if quiet { tr("Unmute microphone") } else { tr("Mute microphone") }, Act::Mic(!quiet));
    }
    if let Some(b) = &st.battery {
        ui.p.icon(battery_glyph(b), foot.cut_left(24.0), 18.0, c.text);
        foot.cut_left(6.0);
        let left = b.minutes.map(|m| format!(" · {}", smooth_core::i18n::span(m as i64 * 60))).unwrap_or_default();
        ui.text(&(smooth_core::i18n::percent(b.percent) + &left), foot, 12.5, 400, c.dim);
    } else if let Some(m) = st.in_use.microphone.first() {
        ui.p.icon(g::MIC, foot.cut_left(20.0), 14.0, c.warn);
        foot.cut_left(6.0);
        ui.text(&tr("{} is listening").replace("{}", &st.app_name(m)), foot, 12.5, 400, c.dim);
    }
}

fn shortcuts(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let focus = st.timer.as_ref().is_some_and(|t| t.focus);
    let tiles: [(char, &str, Option<bool>, Act); 8] = [
        (g::BELL, tr("Quiet"), Some(st.cfg.alerts.do_not_disturb), Act::Set(Rc::new(|c| c.alerts.do_not_disturb ^= true))),
        (g::FOCUS, tr("Focus"), Some(focus), if focus { Act::TimerStop } else { Act::Focus }),
        (
            g::BRUSH,
            match st.cfg.look.effective_sparkle_colors().as_slice() {
                [] => {
                    if c.dark {
                        tr("Dark")
                    } else {
                        tr("Light")
                    }
                }
                [one] => tr(one.label()),
                _ => "Sparkle",
            },
            Some(c.dark),
            {
                let dark = c.dark;
                Act::Set(Rc::new(move |c| {
                    c.look.clear_sparkle();
                    c.look.theme = if dark { smooth_core::config::Theme::Light } else { smooth_core::config::Theme::Dark };
                }))
            },
        ),
        (g::PICTURE, tr("Screenshot"), None, Act::Url("ms-screenclip:".into())),
        (g::PICKER, tr("Colour picker"), None, Act::ColorPicker),
        (g::NIGHT, tr("Night light"), st.night_light, Act::NightLight),
        (g::CAST, tr("Cast"), None, Act::Url("ms-settings-connectabledevices:devicediscovery".into())),
        (g::ACCESS, tr("Accessibility"), None, Act::Url("ms-settings:easeofaccess".into())),
    ];
    let mut it = tiles.into_iter();
    for _ in 0..2 {
        for r in a.cut_top(68.0).columns(4, 2.0) {
            if let Some((gl, l, on, act)) = it.next() {
                small(ui, r, gl, l, on, act);
            }
        }
        a.cut_top(4.0);
    }
}

fn wifi(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.wifi.unwrap_or(false);
    head(ui, &mut a, "Wi-Fi", st.net.wifi.map(|on| (on, Act::Wifi(!on))));
    let mut foot = a.cut_bottom(36.0);
    if on {
        let refresh = foot.cut_left(132.0);
        foot.cut_left(8.0);
        if st.net.scanning {
            ui.button(refresh, None, tr("Refreshing…"), Kind::Quiet, Act::None).glow = None;
        } else {
            ui.button(refresh, Some(g::REFRESH), tr("Refresh"), Kind::Normal, Act::RefreshWifi);
        }
    }
    ui.button(foot, None, tr("Network settings"), Kind::Normal, Act::Url("ms-settings:network-wifi".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::WIFI[0], tr("Wi-Fi is off"), "");
    } else if st.net.blocked && st.net.networks.is_empty() {
        let how = if st.net.ruled { tr("A rule on this PC blocks location") } else { tr("Allow location access for desktop apps") };
        ui.empty(rect(a.x, a.y, a.w, a.h - 40.0), g::PLACE, tr("Windows hides the network list"), how);
        // Under a rule that page has nothing to switch.
        if !st.net.ruled {
            ui.button(rect(a.cx() - 90.0, a.bottom() - 110.0, 180.0, 34.0), None, tr("Open settings"), Kind::Normal, Act::Url("ms-settings:privacy-location".into()));
        }
    } else if st.net.networks.is_empty() {
        ui.empty(a, g::WIFI[4], tr("Looking for networks…"), "");
    } else {
        if st.net.blocked {
            let c = ui.c;
            let r = a.cut_top(48.0);
            a.cut_top(6.0);
            let why = if st.net.ruled { tr("A rule on this PC blocks location") } else { tr("Location is switched off in Windows") };
            if !st.net.ruled {
                ui.spot(r, tr("Open settings"), 12.0, Act::Url("ms-settings:privacy-location".into()));
            }
            let mut r = r.inset(12.0, 0.0);
            ui.p.icon(g::PLACE, r.cut_left(20.0), 15.0, c.accent);
            r.cut_left(12.0);
            ui.text(tr("Only your saved networks"), rect(r.x, r.y + 6.0, r.w, 20.0), 13.0, 600, c.text);
            ui.text(why, rect(r.x, r.y + 25.0, r.w, 16.0), 11.5, 400, c.dim);
        }
        let ask = st.wifi_ask.is_some() as u8 as f32 * 46.0;
        ui.out.body = Some((a, st.net.networks.len() as f32 * 48.0 + ask));
    }
}

fn bluetooth(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    let on = st.net.bluetooth.unwrap_or(false);
    head(ui, &mut a, "Bluetooth", st.net.bluetooth.map(|on| (on, Act::Bluetooth(!on))));
    let foot = a.cut_bottom(36.0);
    ui.button(foot, Some(g::ADD), tr("Devices"), Kind::Normal, Act::Url("ms-settings:bluetooth".into()));
    a.cut_bottom(10.0);
    if !on {
        ui.empty(a, g::BLUETOOTH, tr("Bluetooth is off"), "");
    } else if st.net.devices.is_empty() {
        ui.empty(a, g::BLUETOOTH, tr("No paired devices"), "");
    } else {
        ui.out.body = Some((a, st.net.devices.len() as f32 * 48.0));
    }
}

const BATTERY: f32 = 72.0;
const MODES: f32 = 88.0;
/// A question with its answers next to each other below it.
const ANSWERS: f32 = 64.0;
fn power_height(st: &State) -> f32 {
    let mut y = 0.0;
    if st.battery.is_some() {
        y += BATTERY + GAP;
    }
    if st.mode.is_some() {
        y += SECTION + MODES + GAP;
    }
    if st.rests.is_some() {
        y += SECTION + 2.0 * ANSWERS + GAP;
    }
    // With a single one there is nothing to choose.
    if st.plans.len() > 1 {
        y += SECTION + st.plans.len() as f32 * 42.0 + GAP;
    }
    y - GAP
}
fn power(ui: &mut Ui, mut a: Rect) {
    let gear = rect(a.right() - 32.0, a.y + 2.0, 32.0, 32.0);
    head(ui, &mut a, tr("Power"), None);
    let label = tr("Power settings");
    ui.round_button(gear, g::SETTINGS, label, Act::Url("ms-settings:powersleep".into())).tip = Some(label.into());
    ui.out.body = Some((a, power_height(ui.st)));
}
pub fn mode_glyph(m: Option<Mode>) -> char {
    match m {
        Some(Mode::Efficiency) => g::LEAF,
        Some(Mode::Performance) => g::BOLT,
        _ => g::SPEED,
    }
}
fn power_body(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    // Windows keeps the mode and the times apart for the mains and for the battery.
    let supply = st.battery.map_or("", |b| if b.plugged { tr("Plugged in") } else { tr("On battery") });
    if let Some(b) = &st.battery {
        let r = a.cut_top(BATTERY);
        a.cut_top(GAP);
        ui.card(r);
        let mut r = r.inset(16.0, 0.0);
        let ring = r.cut_left(46.0);
        let col = if b.percent <= 15 && !b.plugged {
            c.bad
        } else if b.saver {
            c.warn
        } else {
            c.good
        };
        ui.p.ring(ring.cx(), ring.cy(), 20.0, 5.0, b.percent as f32 / 100.0, col, c.track);
        let sign = if b.plugged { g::BOLT } else { battery_glyph(b) };
        ui.p.icon(sign, ring, 14.0, c.text);
        r.cut_left(14.0);
        ui.text(&smooth_core::i18n::percent(b.percent), rect(r.x, r.cy() - 23.0, r.w, 25.0), 20.0, 600, c.text);
        let sub = if b.charging {
            tr("Charging").to_string()
        } else if b.plugged {
            tr("Plugged in").to_string()
        } else {
            b.minutes.map_or(tr("On battery").to_string(), |m| tr("{} left").replace("{}", &smooth_core::i18n::span(m as i64 * 60)))
        };
        ui.text(&sub, rect(r.x, r.cy() + 3.0, r.w, 18.0), 12.5, 400, c.dim);
    }
    if let Some(m) = st.mode {
        let row = ui.section(&mut a, MODES, Some(mode_glyph(Some(m))), tr("Mode"), "");
        for (r, x) in row.columns(3, 8.0).into_iter().zip([Mode::Efficiency, Mode::Balanced, Mode::Performance]) {
            let on = x == m;
            if on {
                ui.p.fill_gradient(r, 14.0, &[(0.0, c.accent.alpha(0.38)), (1.0, c.accent.alpha(0.18))], false);
                ui.rim(r, 14.0, 1.4);
            } else {
                ui.p.fill(r, 14.0, c.well);
                ui.rim(r, 14.0, 0.35);
            }
            let sign = rect(r.cx() - 18.0, r.y + 11.0, 36.0, 36.0);
            if on {
                ui.glossy(sign, 18.0);
            } else {
                ui.p.fill(sign, 18.0, c.track);
            }
            ui.p.icon(mode_glyph(Some(x)), sign, 16.0, if on { c.on_accent } else { c.text });
            ui.center(mode_name(x), rect(r.x + 4.0, r.bottom() - 29.0, r.w - 8.0, 18.0), 12.0, if on { 600 } else { 400 }, if on { c.text } else { c.dim });
            ui.spot(r, mode_name(x), 14.0, Act::Mode(x)).role = Role::Radio(on);
        }
    }
    if let Some(rests) = st.rests {
        let mut q = ui.section(&mut a, 2.0 * ANSWERS, Some(g::MOON), tr("Screen and sleep"), supply);
        type Pick = fn(u32) -> Act;
        for (name, now, act) in [(tr("Turn the screen off after"), rests.screen, Act::ScreenOff as Pick), (tr("Sleep after"), rests.sleep, Act::SleepAfter as Pick)] {
            let mut r = q.cut_top(ANSWERS);
            let say = |m: u32| match m {
                0 => tr("Never").to_string(),
                m if m % 60 == 0 => format!("{} {}", m / 60, tr("h")),
                m if m < 60 => format!("{m} {}", tr("min")),
                m => smooth_core::i18n::span(m as i64 * 60),
            };
            let mut line = r.cut_top(22.0).inset(6.0, 0.0);
            let shown = say(now);
            let w = ui.p.measure(&shown, 12.5, 600) + 4.0;
            ui.right(&shown, line.cut_right(w), 12.5, 600, c.text);
            ui.text(name, line, 12.5, 400, c.dim);
            let items: Vec<_> = [5, 15, 30, 60, 0].into_iter().map(|m| (say(m), m == now, act(m))).collect();
            let from = ui.out.spots.len();
            ui.segments(r.cut_top(34.0), &items);
            ui.out.spots[from..].iter_mut().for_each(|s| s.detail = name.into());
        }
    }
    if st.plans.len() > 1 {
        let mut plans = ui.section(&mut a, st.plans.len() as f32 * 42.0, Some(g::SPEED), tr("Plan"), "");
        for p in &st.plans {
            choice(ui, plans.cut_top(42.0).inset(0.0, 2.0), &p.name, p.active, Act::Plan(p.id));
        }
    }
}

fn smooth_panel(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, &format!("smooth-island v{}", env!("CARGO_PKG_VERSION")), None);
    let pers = st.cfg.general.persistence;
    let bar_hidden = st.cfg.general.replace_taskbar;
    let bg_count = tray(st).len();
    let mut card = a.cut_top(74.0);
    a.cut_top(10.0);
    ui.card(card);
    card = card.inset(14.0, 10.0);
    let top = card.cut_top(24.0);
    let badge = if pers { tr("Active") } else { tr("Off") };
    let bw = ui.p.measure(badge, 11.5, 600) + 18.0;
    let mut top_r = top;
    let br = top_r.cut_right(bw).center(bw, 22.0);
    ui.p.fill(br, 11.0, if pers { c.good.alpha(0.22) } else { c.track });
    ui.center(badge, br, 11.5, 600, if pers { c.good } else { c.dim });
    ui.text(tr("Persistence mode"), top_r, 13.5, 600, c.text);
    card.cut_top(4.0);
    let status = format!(
        "{}: {} · {}: {} · {}: {}",
        tr("Windows taskbar"),
        if bar_hidden { tr("Hidden") } else { tr("Visible") },
        tr("Automatic startup"),
        if st.autostart { tr("On") } else { tr("Off") },
        tr("Tray icons"),
        bg_count
    );
    ui.text(&status, card, 11.5, 400, c.dim);

    let mut row = a.cut_top(48.0);
    a.cut_top(4.0);
    ui.p.fill(row, 13.0, c.card);
    ui.toggle(row, 12.0, 13.0, pers, tr("Persistence mode"), Act::Persistence(!pers));
    row = row.inset(12.0, 6.0);
    row.cut_right(54.0);
    ui.text(tr("Persistence mode"), row.cut_top(19.0), 13.0, 600, c.text);
    ui.text(tr("Forced startup and stays above Windows"), row, 11.0, 400, c.dim);

    let mut row2 = a.cut_top(48.0);
    a.cut_top(4.0);
    ui.p.fill(row2, 13.0, c.card);
    ui.toggle(row2, 12.0, 13.0, st.autostart, tr("Start with Windows"), Act::Autostart(!st.autostart));
    row2 = row2.inset(12.0, 0.0);
    row2.cut_right(54.0);
    ui.text(tr("Start with Windows"), row2, 13.0, 500, c.text);

    let mut row3 = a.cut_top(48.0);
    a.cut_top(12.0);
    ui.p.fill(row3, 13.0, c.card);
    ui.toggle(row3, 12.0, 13.0, bar_hidden, tr("Replace the taskbar"), Act::Set(Rc::new(|cfg| cfg.general.replace_taskbar ^= true)));
    row3 = row3.inset(12.0, 0.0);
    row3.cut_right(54.0);
    ui.text(tr("Replace the taskbar"), row3, 13.0, 500, c.text);

    let btns = a.cut_top(36.0).columns(2, 8.0);
    ui.button(btns[0], Some(g::SETTINGS), tr("Settings"), Kind::Normal, Act::Open(What::Settings(Page::General)));
    ui.button(btns[1], Some(g::RESTART), tr("Restart"), Kind::Normal, Act::RestartSmooth);
    a.cut_top(8.0);
    let foot = a.cut_top(36.0).columns(2, 8.0);
    ui.button(
        foot[0],
        None,
        tr("Restore Windows"),
        Kind::Normal,
        Act::Set(Rc::new(|cfg| {
            cfg.general.persistence = false;
            cfg.general.replace_taskbar = false;
        })),
    );
    ui.button(foot[1], Some(g::CLOSE), tr("Quit Smooth"), Kind::Normal, Act::Quit);
}

fn choice(ui: &mut Ui, r: Rect, label: &str, on: bool, act: Act) {
    let c = ui.c;
    if on {
        ui.p.fill(r, 12.0, c.accent.alpha(0.22));
    }
    let mut a = r.inset(12.0, 0.0);
    if on {
        ui.p.icon(g::CHECK, a.cut_right(20.0), 13.0, c.accent);
    }
    ui.text(label, a, 13.0, if on { 600 } else { 400 }, c.text);
    ui.spot(r, label, 12.0, act).role = Role::Radio(on);
}

pub fn body(ui: &mut Ui, q: Quick) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    match q {
        Quick::Tray => {
            for i in tray(st) {
                let r = a.cut_top(46.0).inset(0.0, 2.0);
                let key = st.tray[i].pin_key.clone();
                let label = tray_label(st, i);
                let on = st.cfg.bar.tray_pins.contains(&key);
                ui.p.fill(r, 13.0, c.card);
                ui.toggle(r, 12.0, 13.0, on, &label, toggle_pin(key));
                let mut row = r.inset(12.0, 0.0);
                ui.picture(&IconRef::File(format!("tray:{i}")), row.cut_left(22.0).center(16.0, 16.0));
                row.cut_left(10.0);
                row.cut_right(54.0);
                ui.text(&label, row, 13.0, 500, c.text);
            }
        }
        Quick::Wifi => {
            for w in &st.net.networks {
                let r = a.cut_top(48.0).inset(0.0, 2.0);
                let ask = w.secure && !w.known;
                ui.spot(r, &w.ssid, 12.0, if w.connected { Act::Disconnect } else { Act::Connect(w.ssid.clone(), ask) }).role = Role::Radio(w.connected);
                let mut r = r.inset(12.0, 0.0);
                // How strong a network is, Windows does not tell without the location permission.
                let bars = if st.net.blocked { 4 } else { (w.signal as usize / 25).clamp(1, 4) };
                ui.p.icon(g::WIFI[bars], r.cut_left(20.0), 16.0, if w.connected { c.accent } else { c.text });
                r.cut_left(12.0);
                if w.secure {
                    ui.p.icon(g::LOCK, r.cut_right(18.0), 11.0, c.faint);
                }
                if w.connected {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                    ui.text(tr("Connected"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
                } else if st.net.failed.as_deref() == Some(&w.ssid) {
                    ui.text(&w.ssid, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 400, c.text);
                    ui.text(tr("Could not connect"), rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.warn);
                } else {
                    ui.text(&w.ssid, r, 13.0, 400, c.text);
                }
                if st.wifi_ask.as_deref() == Some(&w.ssid) {
                    let mut f = a.cut_top(46.0).inset(0.0, 4.0);
                    ui.button(f.cut_right(90.0), None, tr("Connect"), Kind::Primary, Act::Submit(Field::WifiPassword));
                    f.cut_right(8.0);
                    ui.field(f, Field::WifiPassword, tr("Password"), Some(g::KEY), 13.0);
                }
            }
        }
        Quick::Bluetooth => {
            for d in &st.net.devices {
                let mut r = a.cut_top(48.0).inset(12.0, 2.0);
                ui.p.icon(g::BLUETOOTH, r.cut_left(20.0), 15.0, if d.connected { c.accent } else { c.dim });
                r.cut_left(12.0);
                if let Some(b) = d.battery {
                    ui.right(&smooth_core::i18n::percent(b), r.cut_right(44.0), 12.5, 600, c.dim);
                }
                ui.text(&d.name, rect(r.x, r.y + 4.0, r.w, 20.0), 13.0, 600, c.text);
                ui.text(if d.connected { tr("Connected") } else { tr("Paired") }, rect(r.x, r.y + 22.0, r.w, 16.0), 11.5, 400, c.dim);
            }
        }
        Quick::Sound => {
            let mut out = ui.section(&mut a, st.sound.devices.len() as f32 * 44.0, Some(g::SPEAKER), tr("Play through"), "");
            for d in &st.sound.devices {
                let r = out.cut_top(44.0).inset(0.0, 2.0);
                choice(ui, r, &d.name, d.id == st.sound.device, Act::Output(d.id.clone()));
            }
            let apps = ui.section(&mut a, session_height(st), Some(g::APPS), tr("Apps"), "");
            sessions(ui, apps);
        }
        Quick::Power => power_body(ui, a),
        Quick::Main if st.mixer => sessions(ui, a),
        _ => {}
    }
}

fn sound_height(st: &State) -> f32 {
    2.0 * (SECTION + GAP) + st.sound.devices.len() as f32 * 44.0 + session_height(st)
}
fn session_height(st: &State) -> f32 {
    st.sound.sessions.len().max(1) as f32 * 56.0
}

fn sessions(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    if st.sound.sessions.is_empty() {
        ui.text(tr("Nothing is playing"), a.cut_top(40.0).inset(4.0, 0.0), 13.0, 400, c.faint);
    }
    for s in &st.sound.sessions {
        let mut r = a.cut_top(56.0).inset(4.0, 2.0);
        let name = if s.exe.is_empty() { tr("System sounds").to_string() } else { st.app_name(&s.exe) };
        let i = r.cut_left(32.0).center(30.0, 30.0);
        if s.exe.is_empty() {
            ui.p.icon(g::SPEAKER, i, 18.0, c.dim);
        } else {
            ui.picture(&IconRef::App(s.exe.clone()), i);
        }
        ui.spot(i, &format!("{} {name}", if s.muted { tr("Unmute") } else { tr("Mute") }), 9.0, Act::MuteApp(s.exe.clone(), !s.muted)).role = Role::Toggle(s.muted);
        r.cut_left(12.0);
        let mut top = r.cut_top(24.0);
        ui.right(&if s.muted { tr("Muted").to_string() } else { percent(s.volume) }, top.cut_right(64.0), 11.5, 400, c.dim);
        ui.text(&name, top, 12.5, 600, c.text);
        let line = r.cut_top(18.0);
        let v = if s.muted { 0.0 } else { s.volume };
        let b = rect(line.x, line.cy() - 3.0, line.w, 6.0);
        ui.p.fill(b, 3.0, c.track);
        ui.p.fill(rect(b.x, b.y, (b.w * v).max(6.0), 6.0), 3.0, c.accent);
        ui.p.circle(b.x + 6.0 + (b.w - 12.0) * v, b.cy(), 7.0, c.accent.mix(c.text, 0.35));
        let s = ui.spot(line, &name, 0.0, Act::Slide(Slide::App(s.exe.clone())));
        s.role = Role::Slider;
        s.glow = None;
        s.value = v;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mixer_keeps_volume_and_tray_in_place() {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        let mut st = State::new(Default::default(), look);
        let ctx = Ctx { apps: 10, monitor: 1, w: 1920.0, h: 1080.0 };
        let closed = size(&st, ctx, Quick::Main);
        st.mixer = true;
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 56.0);
        st.sound.sessions = vec![smooth_platform::audio::Session { exe: String::new(), volume: 0.5, muted: false, playing: true }; 10];
        assert_eq!(size(&st, ctx, Quick::Main), closed);
        assert_eq!(session_height(&st), 560.0);
    }
}
