//! Settings. Each page is a list of rows; every change applies at once.
use super::bar::{limit, utc};
use super::welcome::mark;
use crate::state::*;
use crate::ui::*;
use smooth_core::config::*;
use smooth_core::date::minutes;
use smooth_core::i18n::{plural, tr};
use smooth_core::release::Version;
use smooth_core::usage::seats;
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const W: f32 = 880.0;
pub const H: f32 = 620.0;
const NAV: f32 = 216.0;
const ROW_PAD: f32 = 16.0;
const ROW_RADIUS: f32 = 12.0;
/// Between a row and the edge of its card.
const EDGE: f32 = 4.0;

fn page(p: Page) -> (char, &'static str) {
    match p {
        Page::General => (g::SETTINGS, tr("General")),
        Page::Look => (g::BRUSH, tr("Appearance")),
        Page::Bar => (g::APPS, tr("Bar")),
        Page::Home => (g::HOME, tr("Home panel")),
        Page::Search => (g::SEARCH, tr("Start and search")),
        Page::Alerts => (g::BELL, tr("Notifications")),
        Page::Keys => (g::KEYBOARD, tr("Shortcuts")),
        Page::Ai => (g::BOLT, tr("AI limits")),
        Page::Feeds => (g::GLOBE, tr("Weather and accounts")),
        Page::Privacy => (g::SHIELD, tr("Privacy")),
        Page::About => (g::INFO, tr("About")),
    }
}

pub fn draw(ui: &mut Ui, p: Page) {
    let c = ui.c;
    let mut a = ui.p.area();
    let mut nav = a.cut_left(NAV).inset(12.0, 14.0);
    let mut top = nav.cut_top(46.0);
    top.cut_left(8.0);
    mark(ui, top.cut_left(22.0).center(20.0, 20.0));
    top.cut_left(10.0);
    ui.text(smooth_core::APP, top, 15.0, 600, c.text);
    nav.cut_top(6.0);
    for x in Page::ALL {
        let r = nav.cut_top(40.0).inset(0.0, 1.5);
        let on = x == p;
        let (gl, name) = page(x);
        if on {
            ui.out.ring = Some((r, 12.0));
        }
        ui.spot(r, name, 12.0, Act::Open(What::Settings(x))).role = Role::Radio(on);
        let mut q = r.inset(8.0, 0.0);
        let sign = q.cut_left(24.0).center(24.0, 24.0);
        if on {
            ui.chip(sign, gl, c.accent);
        } else {
            ui.p.icon(gl, sign, 14.5, c.dim);
        }
        q.cut_left(9.0);
        ui.text(name, q, 13.0, if on { 600 } else { 400 }, c.text);
        if x == Page::About && ui.st.update.newer().is_some() {
            ui.p.circle(r.right() - 14.0, r.cy(), 3.5, c.accent);
        }
    }
    ui.p.fill(rect(a.x, a.y + 16.0, 1.0, a.h - 32.0), 0.0, c.line);
    let mut a = a.inset(26.0, 16.0);
    let mut head = a.cut_top(42.0);
    ui.round_button(head.cut_right(34.0).center(32.0, 32.0), g::CLOSE, tr("Close"), Act::Close);
    ui.chip(head.cut_left(32.0).center(32.0, 32.0), page(p).0, c.accent);
    head.cut_left(12.0);
    ui.text(page(p).1, head, 20.0, 600, c.text);
    a.cut_top(8.0);
    // Measure the page by laying it out without painting.
    let h = {
        let mut l = List { ui, a: rect(0.0, 0.0, a.w, 1e5), dry: true, open: false, groups: vec![] };
        rows(&mut l, p);
        1e5 - l.a.h
    };
    ui.out.body = Some((a, h + 12.0));
}

pub fn body(ui: &mut Ui, p: Page) {
    let a = ui.p.area();
    // First only to see how far each section reaches, as its card lies below all of it.
    let groups = {
        let mut l = List { ui, a, dry: true, open: false, groups: vec![] };
        rows(&mut l, p);
        l.groups
    };
    groups.iter().for_each(|r| ui.card(*r));
    rows(&mut List { ui, a, dry: false, open: false, groups: vec![] }, p);
}

struct List<'u, 'a, 'p> {
    ui: &'u mut Ui<'a, 'p>,
    a: Rect,
    dry: bool,
    /// Whether the next row belongs to the card of the one before.
    open: bool,
    groups: Vec<Rect>,
}

type Pick<'x> = (&'x str, bool, Change);

impl List<'_, '_, '_> {
    /// The place for a row, `h` high, in the card of its section.
    fn place(&mut self, h: f32) -> Rect {
        let r = self.a.cut_top(h);
        match self.groups.last_mut().filter(|_| self.open) {
            Some(all) => {
                all.h += h;
                if !self.dry {
                    self.ui.p.fill(rect(r.x + ROW_PAD, r.y - 0.5, r.w - 2.0 * ROW_PAD, 1.0), 0.0, self.ui.c.line);
                }
            }
            None => self.groups.push(r),
        }
        self.open = true;
        r.inset(EDGE, 3.0)
    }
    fn section(&mut self, s: &str) {
        self.open = false;
        self.a.cut_top(10.0);
        let r = self.a.cut_top(28.0);
        if !self.dry {
            self.ui.text(s, r.inset(6.0, 0.0), 12.5, 600, self.ui.c.text.alpha(0.8));
        }
    }
    /// Inline controls use the padded content area. A switch uses the entire card.
    fn row(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        self.card(title, sub, ctl).map(|r| r.inset(ROW_PAD - EDGE, 0.0))
    }
    fn card(&mut self, title: &str, sub: &str, ctl: f32) -> Option<Rect> {
        let r = self.place(if sub.is_empty() { 48.0 } else { 60.0 });
        if self.dry {
            return None;
        }
        let c = self.ui.c;
        let q = r.inset(ROW_PAD - EDGE, 0.0);
        let w = q.w - ctl - 14.0;
        if sub.is_empty() {
            self.ui.text(title, rect(q.x, q.y, w, q.h), 13.5, 400, c.text);
        } else {
            self.ui.text(title, rect(q.x, q.y + 9.0, w, 20.0), 13.5, 400, c.text);
            self.ui.text(sub, rect(q.x, q.y + 29.0, w, 18.0), 12.0, 400, c.faint);
        }
        Some(r)
    }
    fn toggle(&mut self, title: &str, sub: &str, on: bool, f: fn(&mut Config)) {
        self.switch(title, sub, on, Act::Set(Rc::new(f)));
    }
    fn switch(&mut self, title: &str, sub: &str, on: bool, act: Act) {
        if let Some(r) = self.card(title, sub, 44.0) {
            self.ui.toggle(r, ROW_PAD - EDGE, ROW_RADIUS, on, title, act);
        }
    }
    fn pick(&mut self, title: &str, sub: &str, items: &[Pick]) {
        self.choose(title, sub, &items.iter().map(|(l, on, f)| (l.to_string(), *on, Act::Set(f.clone()))).collect::<Vec<_>>());
    }
    fn choose(&mut self, title: &str, sub: &str, items: &[(String, bool, Act)]) {
        let w = items.iter().map(|i| self.ui.p.measure(&i.0, 12.5, 600)).fold(0.0, f32::max) + 26.0;
        let w = (w * items.len() as f32).min((self.a.w - 2.0 * ROW_PAD) * 0.62);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 17.0, w, 34.0);
        let from = self.ui.out.spots.len();
        self.ui.segments(r, items);
        // Whoever cannot see the row hears which one it is.
        self.ui.out.spots[from..].iter_mut().for_each(|s| s.detail = title.into());
    }
    /// A choice among many, which opens as a menu under the pointer.
    fn select(&mut self, title: &str, sub: &str, label: &str, widest: f32, menu: Menu) {
        let w = (widest + 52.0).min((self.a.w - 2.0 * ROW_PAD) * 0.5);
        let Some(q) = self.row(title, sub, w) else { return };
        let r = rect(q.right() - w, q.cy() - 16.0, w, 32.0);
        self.ui.p.icon(g::DOWN, rect(r.right() - 30.0, r.y, 20.0, r.h), 12.0, self.ui.c.dim);
        self.ui.button(r.inset(0.0, 0.0), None, label, Kind::Normal, Act::Open(What::Menu(menu))).detail = title.into();
    }
    fn button(&mut self, title: &str, sub: &str, label: &str, act: Act) {
        let w = self.ui.p.measure(label, 13.0, 600) + 32.0;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.button(rect(q.right() - w, q.cy() - 16.0, w, 32.0), None, label, Kind::Normal, act).detail =
                [title, sub].iter().filter(|s| !s.is_empty()).map(|s| s.to_string()).collect::<Vec<_>>().join(", ");
        }
    }
    fn field(&mut self, title: &str, sub: &str, f: Field, hint: &str) {
        let w = (self.a.w - 2.0 * ROW_PAD) * 0.36;
        if let Some(q) = self.row(title, sub, w) {
            self.ui.field(rect(q.right() - w, q.cy() - 17.0, w, 34.0), f, hint, None, 13.0);
            if let Some(s) = self.ui.out.spots.last_mut() {
                s.detail = title.into();
            }
        }
    }
    fn note(&mut self, s: &str) {
        self.open = false;
        let w = self.a.w - 8.0;
        let h = self.ui.p.shared().measure(s, 12.5, 400, Some(w)).1;
        let r = self.a.cut_top(h + 12.0);
        if !self.dry {
            self.ui.para(s, rect(r.x + 4.0, r.y + 4.0, w, h), 12.5, self.ui.c.dim);
        }
    }
}

macro_rules! picks {
    ($cur:expr, $a:ident . $b:ident; $($label:expr => $val:expr),+ $(,)?) => {
        &[$(($label, $cur == $val, Rc::new(|c: &mut Config| c.$a.$b = $val) as Change)),+]
    };
}

pub fn island_name(i: Island) -> &'static str {
    match i {
        Island::Status => tr("Clock and status"),
        Island::Tray => tr("Tray icons"),
        Island::Pill => tr("Pill"),
        Island::Apps => tr("Apps"),
        Island::Memory => tr("Memory"),
        Island::Cpu => tr("Processor"),
        Island::Gpu => tr("Graphics card"),
        Island::Disk => tr("Disks"),
        Island::Network => tr("Network"),
        Island::Ai => tr("AI limits"),
        Island::Github => "GitHub",
        Island::ScreenTime => tr("Screen time"),
        Island::Wallpaper => tr("Wallpaper"),
        Island::System => tr("System"),
        Island::ShowDesktop => tr("Show desktop"),
    }
}

fn rows(l: &mut List, p: Page) {
    let st = l.ui.st;
    let cfg = &st.cfg;
    match p {
        Page::General => {
            l.section(tr("Basics"));
            let all = smooth_core::i18n::locales();
            let label = smooth_core::i18n::find(&cfg.general.language).map_or(tr("Auto"), |l| l.name());
            let widest = all.iter().map(|l| l.name()).chain([tr("Auto")]).map(|n| l.ui.p.measure(n, 13.0, 600)).fold(0.0, f32::max);
            l.select(tr("Language"), "", label, widest, Menu::Language);
            l.field(tr("What to call you"), "", Field::Name, st.user.split(' ').next().unwrap_or(""));
            l.pick(tr("Size"), "", picks!(cfg.general.size, general.size; tr("Small") => Size::Small, tr("Normal") => Size::Normal, tr("Large") => Size::Large, tr("Larger") => Size::Larger));
            l.pick(tr("Clock"), "", picks!(cfg.general.clock, general.clock; tr("Automatic") => Clock::Auto, tr("24 h") => Clock::H24, tr("12 h") => Clock::H12));
            l.toggle(tr("Show seconds"), "", cfg.general.clock_seconds, |c| c.general.clock_seconds ^= true);
            l.toggle(tr("Week starts on Monday"), "", cfg.general.week_starts_monday, |c| c.general.week_starts_monday ^= true);
            l.section("Windows");
            l.switch(tr("Persistence mode"), tr("Forced startup and stays above Windows"), cfg.general.persistence, Act::Persistence(!cfg.general.persistence));
            l.switch(tr("Start with Windows"), "", st.autostart, Act::Autostart(!st.autostart));
            l.toggle(tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), cfg.general.replace_taskbar, |c| c.general.replace_taskbar ^= true);
            l.toggle(tr("Step aside for games"), tr("Hides the bar in full-screen games. Win and Alt+Tab follow your shortcut settings"), cfg.games.step_aside, |c| c.games.step_aside ^= true);
        }
        Page::Look => {
            l.section(tr("Glass"));
            let theme_pick = |t: Theme| -> Pick<'static> {
                let label = match t {
                    Theme::Dark => tr("Dark"),
                    Theme::Light => tr("Light"),
                    Theme::Auto => tr("Like Windows"),
                };
                (
                    label,
                    !cfg.look.sparkle_active() && cfg.look.theme == t,
                    Rc::new(move |c: &mut Config| {
                        c.look.clear_sparkle();
                        c.look.theme = t;
                    }),
                )
            };
            l.pick(tr("Theme"), "", &[theme_pick(Theme::Dark), theme_pick(Theme::Light), theme_pick(Theme::Auto)]);
            let sparkle_colors = cfg.look.effective_sparkle_colors();
            sparkle_colors_row(l, &sparkle_colors);
            if !sparkle_colors.is_empty() {
                let fade_on = sparkle_colors.len() > 1 && cfg.look.sparkle_fade;
                let fade_sub = if sparkle_colors.len() <= 1 { tr("Enable to add a second colour") } else { tr("Smooth transition between selected Sparkle colours") };
                l.switch(tr("Fade"), fade_sub, fade_on, Act::Set(Rc::new(move |c| c.look.set_sparkle_fade(!fade_on))));
                if fade_on {
                    l.toggle(tr("Animate fade"), tr("Turn off for a static gradient"), cfg.look.sparkle_animate_fade, |c| c.look.sparkle_animate_fade ^= true);
                    if cfg.look.sparkle_animate_fade {
                        l.pick(tr("Fade mode"), "", picks!(cfg.look.sparkle_directional, look.sparkle_directional; tr("Uniform") => false, tr("Directional") => true));
                    }
                    if !cfg.look.sparkle_animate_fade || cfg.look.sparkle_directional {
                        sparkle_direction_row(l, cfg.look.sparkle_direction);
                    }
                    if cfg.look.sparkle_animate_fade {
                        let dur = cfg.look.sparkle_duration.clamp(0.5, 6.0);
                        if let Some(q) = l.row(tr("Duration"), "", 244.0) {
                            let label = format!("{dur:.1} s");
                            let lw = l.ui.p.measure(&label, 12.5, 600) + 4.0;
                            l.ui.text(&label, rect(q.right() - lw, q.y, lw, q.h), 12.5, 600, l.ui.c.dim);
                            let r = rect(q.right() - 244.0, q.cy() - 15.0, 186.0, 30.0);
                            l.ui.slider(r, ((dur - 0.5) / 5.5).clamp(0.0, 1.0), None, tr("Duration"), Slide::SparkleDuration);
                        }
                    }
                }
                l.toggle(tr("Contour lines"), tr("Topographic curves in the background"), cfg.look.sparkle_lines, |c| c.look.sparkle_lines ^= true);
                if cfg.look.sparkle_lines {
                    l.toggle(tr("Animate background"), tr("Keep the lines moving continuously"), cfg.look.sparkle_animate_lines, |c| c.look.sparkle_animate_lines ^= true);
                    l.toggle(tr("React to cursor"), tr("Distort lines near the pointer and ripple on click"), cfg.look.sparkle_cursor, |c| c.look.sparkle_cursor ^= true);
                }
            }
            l.pick(
                tr("Background"),
                tr("Live blurs what is behind; wallpaper costs less"),
                picks!(cfg.look.glass, look.glass; tr("Liquid") => Glass::Liquid, tr("Live") => Glass::Live, tr("Wallpaper") => Glass::Wallpaper, tr("Solid") => Glass::Solid),
            );
            if let Some(q) = l.row(tr("Tint"), tr("How strongly the glass is coloured"), 230.0) {
                let r = rect(q.right() - 220.0, q.cy() - 15.0, 220.0, 30.0);
                l.ui.slider(r, (cfg.look.tint - 0.3) / 0.65, None, tr("Tint"), Slide::Tint);
            }
            accent(l);
            l.field(tr("Typeface"), tr("Name of an installed font; empty for the system one"), Field::Font, "Segoe UI");
            l.toggle(tr("Show brightness and volume percentages"), "", cfg.look.slider_values, |c| c.look.slider_values ^= true);
            l.section(tr("Windows of other programs"));
            l.pick(
                tr("Title bars"),
                tr("Programs that draw their own stay as they are"),
                picks!(cfg.frames.material, frames.material; tr("Unchanged") => Material::Own, "Mica" => Material::Mica, "Mica Alt" => Material::Alt, tr("Acrylic") => Material::Acrylic),
            );
            l.toggle(tr("Dark title bars"), tr("Also for older programs, while Windows shows programs in dark"), cfg.frames.dark, |c| c.frames.dark ^= true);
            l.pick(
                tr("Corners"),
                "",
                picks!(cfg.frames.corners, frames.corners; tr("Unchanged") => Corners::Own, tr("Square") => Corners::Square, tr("Small") => Corners::Small, tr("Round") => Corners::Round),
            );
            if cfg.frames.on() {
                l.note(tr("A right click on an app in the bar leaves its windows out. Games are never touched."));
            }
            l.section(tr("Motion"));
            l.pick(
                tr("Animations"),
                tr("Smooth's own GPU springs and transitions"),
                picks!(cfg.look.animations, look.animations; tr("On") => Animations::On, tr("Automatic") => Animations::Auto, tr("Off") => Animations::Off),
            );
            l.pick(tr("Character"), "", picks!(cfg.look.style, look.style; tr("Springy") => MotionStyle::Springy, tr("Calm") => MotionStyle::Calm));
            l.pick(tr("Speed"), "", picks!(cfg.look.speed, look.speed; tr("Relaxed") => MotionSpeed::Relaxed, tr("Normal") => MotionSpeed::Normal, tr("Snappy") => MotionSpeed::Snappy));
            l.toggle(tr("Scroll long titles"), "", cfg.look.marquee, |c| c.look.marquee ^= true);
            l.toggle(tr("Colour from the album cover"), "", cfg.look.album_colour, |c| c.look.album_colour ^= true);
            l.toggle(tr("Animated wallpaper"), tr("It flows slowly behind the icons, and rests while windows cover it"), cfg.look.animated_wallpaper, |c| c.look.animated_wallpaper ^= true);
            if cfg.look.animated_wallpaper {
                l.toggle(tr("Clock on the desktop"), "", cfg.look.desktop_clock, |c| c.look.desktop_clock ^= true);
            }
            if cfg.look.animations == Animations::Auto && !st.look.animations {
                l.note(tr("Animation effects are switched off in Windows, so everything appears at once here too."));
            }
        }
        Page::Bar => {
            l.section(tr("Position"));
            l.pick(tr("Place on the screen"), "", picks!(cfg.bar.edge, bar.edge; tr("Bottom") => Edge::Bottom, tr("Top") => Edge::Top));
            l.toggle(tr("Dynamic Island"), tr("Floating capsule at the top center under the camera"), cfg.bar.dynamic_island, |c| c.bar.dynamic_island ^= true);
            if cfg.bar.dynamic_island {
                l.pick(tr("Bar size"), "", picks!(cfg.bar.size, bar.size; tr("Small") => Amount::Small, tr("Normal") => Amount::Normal, tr("Large") => Amount::Large));
                l.pick(tr("Island size"), "", picks!(cfg.bar.island_size, bar.island_size; tr("Small") => Amount::Small, tr("Normal") => Amount::Normal, tr("Large") => Amount::Large));
                l.toggle(tr("Introduce new songs"), tr("The island opens for a moment with title and artist"), cfg.bar.island_songs, |c| c.bar.island_songs ^= true);
                l.toggle(tr("Time and weather"), tr("The time next to the music, the weather when nothing plays, and how many notifications wait"), cfg.bar.island_clock, |c| {
                    c.bar.island_clock ^= true
                });
                l.toggle(tr("Claude Code and Codex limits"), tr("The island shows them next to the music or the time"), cfg.bar.island_quota, |c| c.bar.island_quota ^= true);
                l.toggle(tr("Show only what matters"), tr("Hides a full battery, and disks that have room"), cfg.bar.tidy, |c| c.bar.tidy ^= true);
            }
            if cfg.bar.dynamic_island && cfg.bar.edge == Edge::Bottom {
                l.toggle(tr("Adapt to the active window"), tr("Rest the pointer at the top center to expand over tabs"), cfg.bar.adaptive_island, |c| c.bar.adaptive_island ^= true);
                if cfg.bar.adaptive_island {
                    l.toggle(tr("Match the colour of the island"), tr("A shade of the dark window behind it, so that it stays visible"), cfg.bar.island_tone, |c| c.bar.island_tone ^= true);
                }
            }
            l.toggle(tr("On every screen"), "", cfg.bar.all_screens, |c| c.bar.all_screens ^= true);
            if cfg.bar.all_screens {
                l.pick(
                    tr("Open apps"),
                    tr("On the bar of each screen"),
                    picks!(cfg.bar.apps_on, bar.apps_on; tr("All") => AppsOn::Everywhere, tr("All on main") => AppsOn::MainAndOwn, tr("Only its own") => AppsOn::Own),
                );
            }
            l.toggle(tr("Floating panels"), tr("Open panels without moving the icons on the bar"), cfg.bar.floating_panels, |c| c.bar.floating_panels ^= true);
            l.pick(
                tr("Hide by itself"),
                tr("Touch the screen edge to bring it back"),
                picks!(cfg.bar.hide, bar.hide; tr("Never") => Hide::Never, tr("When in the way") => Hide::Covered, tr("Always") => Hide::Always),
            );
            match cfg.bar.hide {
                Hide::Never => l.toggle(tr("Keep space for the bar"), tr("Maximised windows end above it"), cfg.bar.reserve_space, |c| c.bar.reserve_space ^= true),
                Hide::Covered => l.note(tr("The bar leaves while a window reaches it. The pill still comes out for notifications, codes and the volume.")),
                Hide::Always => l.note(tr("The pill still comes out for notifications, codes and the volume.")),
            }
            l.section(tr("Islands"));
            l.note(tr("Drag islands along the bar to arrange them."));
            l.button(tr("Tray icons"), "", tr("Choose"), Act::Open(What::Quick(Quick::Tray)));
            for i in Island::ALL.iter().copied().filter(|i| !i.fixed() && *i != Island::Tray) {
                let on = cfg.bar.order.contains(&i);
                l.switch(island_name(i), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
            }
            if cfg.bar.order.contains(&Island::Disk) {
                l.pick(tr("On the disk island"), "", picks!(cfg.bar.disk, bar.disk; tr("Free space") => DiskShows::Free, tr("Activity") => DiskShows::Activity));
            }
            l.section(tr("Apps"));
            l.note(tr("Drop an app onto another to put both in a group. Drag it out to take it back."));
            l.toggle(tr("Group apps by theme"), tr("Games, messages, music and more each get a group"), cfg.bar.smart_groups, |c| c.bar.toggle_smart_groups());
            l.toggle(tr("Middle-click to close an app"), tr("Closes all its windows instead of opening a new one"), cfg.bar.middle_click_closes, |c| c.bar.middle_click_closes ^= true);
            if let Some(q) = l.row(tr("App icon size"), "", 250.0) {
                let size = cfg.bar.icon_size;
                let slider = rect(q.right() - 198.0, q.cy() - 14.0, 132.0, 28.0);
                let range = Bar::ICON_SIZE_MAX - Bar::ICON_SIZE_MIN;
                l.ui.slider(slider, (size - Bar::ICON_SIZE_MIN) / range, None, tr("App icon size"), Slide::IconSize);
                let color = l.ui.c.text;
                l.ui.right(&format!("{} px", size as u32), rect(q.right() - 58.0, q.y, 58.0, q.h), 12.5, 400, color);
            }
            l.toggle(tr("Magnify icons"), "", cfg.bar.magnify, |c| c.bar.magnify ^= true);
            if cfg.bar.magnify && cfg.bar.dynamic_island {
                l.pick(tr("How much they grow"), "", picks!(cfg.bar.magnify_by, bar.magnify_by; tr("Subtle") => Amount::Small, tr("Normal") => Amount::Normal, tr("Strong") => Amount::Large));
            }
            l.toggle(tr("Show names while pointing"), "", cfg.bar.labels, |c| c.bar.labels ^= true);
            for id in &cfg.bar.hidden_apps {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Hidden from the bar"), tr("Show again"), Act::Set(Rc::new(move |c| c.bar.hidden_apps.retain(|x| *x != k))));
            }
        }
        Page::Home => {
            l.section(tr("What the pill opens"));
            l.toggle(tr("Music"), "", cfg.home.media, |c| c.home.media ^= true);
            l.toggle(tr("Timer and focus"), "", cfg.home.timer, |c| c.home.timer ^= true);
            l.toggle(tr("Stash"), tr("Remembers what you copied"), cfg.home.stash, |c| c.home.stash ^= true);
            l.toggle(tr("To do"), "", cfg.home.todo, |c| c.home.todo ^= true);
            l.toggle(tr("Notifications"), "", cfg.home.notifications, |c| c.home.notifications ^= true);
            l.toggle(tr("Calendar"), "", cfg.home.calendar, |c| c.home.calendar ^= true);
            if cfg.home.calendar {
                l.toggle(tr("Change months with the mouse wheel"), "", cfg.home.wheel_months, |c| c.home.wheel_months ^= true);
            }
            l.section(tr("Focus"));
            l.pick(tr("Length"), "", picks!(cfg.home.focus_minutes, home.focus_minutes; "15" => 15, "25" => 25, "45" => 45, "60" => 60, "90" => 90));
        }
        Page::Search => {
            l.section(tr("Search"));
            l.pick(
                tr("Search the web with"),
                "",
                picks!(cfg.search.engine, search.engine; "Google" => Engine::Google, "DuckDuckGo" => Engine::DuckDuckGo, "Bing" => Engine::Bing, "Brave" => Engine::Brave),
            );
            l.toggle(tr("Find files"), tr("Uses the index Windows already keeps"), cfg.search.files, |c| c.search.files ^= true);
            l.section(tr("Start"));
            l.toggle(tr("Show recent files"), "", cfg.search.recent, |c| c.search.recent ^= true);
            l.toggle(tr("Show all apps"), tr("Without them only the pinned ones; search still finds everything"), cfg.search.all_apps, |c| c.search.all_apps ^= true);
            l.section(tr("Good to know"));
            l.note(tr("Type a sum to calculate it, “timer 10” to start a timer, “yt”, “gh”, “wiki” or “maps” and a few words to search there."));
        }
        Page::Alerts => {
            l.section(tr("Notifications"));
            l.toggle(tr("Do not disturb"), tr("New ones wait quietly in the home panel"), cfg.alerts.do_not_disturb, |c| c.alerts.do_not_disturb ^= true);
            l.toggle(tr("Show in the pill"), "", cfg.alerts.in_pill, |c| c.alerts.in_pill ^= true);
            l.toggle(tr("Hide the banners of Windows"), tr("The pill shows the same. Calls and alarms stay, for their buttons"), cfg.alerts.hide_banners, |c| c.alerts.hide_banners ^= true);
            l.pick(tr("For how long"), "", picks!(cfg.alerts.seconds, alerts.seconds; tr("4 s") => 4, tr("6 s") => 6, tr("10 s") => 10, tr("20 s") => 20));
            l.pick(
                tr("Keep them for"),
                tr("Repeated ones, old ones and too many from one app go by themselves"),
                picks!(cfg.alerts.keep_hours, alerts.keep_hours; tr("1 hour") => 1, tr("8 hours") => 8, tr("24 h") => 24, tr("Always") => 0),
            );
            l.toggle(tr("Clear them when their app is opened"), tr("You have seen them there"), cfg.alerts.read_on_open, |c| c.alerts.read_on_open ^= true);
            l.toggle(tr("Offer login codes"), tr("A code from a message is one click from the clipboard"), cfg.alerts.codes, |c| c.alerts.codes ^= true);
            if cfg.alerts.codes {
                l.toggle(tr("Copy codes by themselves"), tr("Ready to paste as soon as they arrive"), cfg.alerts.copy_codes, |c| c.alerts.copy_codes ^= true);
            }
            l.toggle(tr("Screenshots"), tr("They wait in the pill for a moment, to be dragged where you need them"), cfg.alerts.shots, |c| c.alerts.shots ^= true);
            l.section("T3 Code");
            l.pick(
                tr("Agents"),
                if st.found.t3.is_some() { tr("The pill tells, a click opens the thread") } else { tr("T3 Code is not on this computer") },
                picks!(cfg.alerts.agents, alerts.agents; tr("Off") => Agents::Off, tr("When needed") => Agents::Needed, tr("Also when done") => Agents::All),
            );
            l.section(tr("From other programs"));
            for id in &cfg.alerts.muted {
                let k = id.clone();
                l.button(&st.app_name(id), tr("Muted"), tr("Unmute"), Act::Set(Rc::new(move |c| c.alerts.muted.retain(|x| *x != k))));
            }
            if st.notes_access != smooth_platform::notify::Access::Open {
                let (what, how, to) = super::home::blocked(st.notes_access);
                l.button(what, how, tr("Open settings"), Act::Url(to.into()));
            }
            if !cfg.alerts.hide_banners {
                l.button(tr("Windows shows its own banners too"), tr("You can switch them off there"), tr("Open settings"), Act::Url("ms-settings:notifications".into()));
            }
        }
        Page::Keys => {
            l.section(tr("Taken over from Windows"));
            l.toggle(tr("Windows key"), tr("Start, Win+1–9, Win+A, Win+N, Win+B, Win+S"), cfg.general.win_key, |c| c.general.win_key ^= true);
            l.toggle("Alt+Tab", tr("Live window switcher; type to filter, Del closes"), cfg.general.alt_tab, |c| c.general.alt_tab ^= true);
            l.toggle(tr("Volume keys"), tr("The pill shows the volume instead of the Windows bubble"), cfg.general.media_keys, |c| c.general.media_keys ^= true);
            l.toggle(
                "Win+V",
                if cfg.feeds.clipboard { tr("What you copied, with pictures and a search") } else { tr("Needs “Remember what I copy”, under Privacy") },
                cfg.general.clips_key,
                |c| c.general.clips_key ^= true,
            );
            l.section(tr("Sound and calls"));
            l.toggle(tr("Quick mute"), tr("Works in every app, also in games"), cfg.general.call_keys, |c| c.general.call_keys ^= true);
            l.section(tr("All shortcuts"));
            for (k, t) in [
                ("Win", tr("Start and search")),
                ("Win + 1…9", tr("Open or switch to an app on the bar")),
                ("Win + Shift + 1…9", tr("New window of that app")),
                ("Win + A", tr("Quick settings")),
                ("Win + N", tr("Notifications")),
                ("Win + B", tr("Apps in the background")),
                ("Win + V", tr("What you copied")),
                ("Win + Ctrl + V", tr("Sound")),
                ("Win + Alt + K", tr("Microphone on or off")),
                ("Win + Alt + D", tr("Microphone in Discord on or off")),
                ("Win + Alt + H", tr("All sound in Discord on or off")),
                ("Win + Alt + A", tr("Sound of the app in front on or off")),
                ("Alt + Tab", tr("Switch windows")),
                ("Ctrl + ↵", tr("Open a result as administrator")),
                ("Esc", tr("Close")),
            ] {
                if let Some(q) = l.row(t, "", 190.0) {
                    let w = l.ui.p.measure(k, 12.5, 600) + 20.0;
                    let r = rect(q.right() - w, q.cy() - 13.0, w, 26.0);
                    l.ui.p.fill(r, 8.0, l.ui.c.track);
                    l.ui.center(k, r, 12.5, 600, l.ui.c.dim);
                }
            }
            l.note(tr("While a window that runs as administrator is in front, Windows keeps these keys to itself."));
        }
        Page::Ai => {
            l.section(tr("Where the numbers come from"));
            match st.found.t3 {
                Some(n) => {
                    let sub = format!("{} {}", tr("Found:"), plural(n as u64, "account with limits", "accounts with limits"));
                    l.toggle("T3 Code", &sub, cfg.ai.t3, |c| c.ai.t3 ^= true)
                }
                None => {
                    l.row("T3 Code", tr("Not on this PC. It knows the limits of all accounts you use in it"), 0.0);
                }
            }
            if st.found.claude_code == Some(false) && !st.accounts.iter().any(|p| p.id == "claude") {
                l.button("Claude Code", tr("Sign in to its command line once; the app keeps its own sign-in to itself"), tr("Sign in"), Act::ClaudeSignIn);
            } else if !st.claude_ready && (st.found.claude_code.is_some() || !cfg.ai.claude && !st.found.claude) {
                l.toggle("Claude Code", tr("Asks the Claude Code on this PC, which costs nothing"), cfg.ai.claude, |c| c.ai.claude ^= true);
            } else {
                let (now, sub) = match (cfg.ai.claude, st.claude_ready, st.found.claude) {
                    (true, true, _) => (Claude::Code, tr("Connected: limits update while you use it")),
                    (true, _, true) => (Claude::App, tr("Claude Code also tells when limits start over")),
                    (false, _, true) => (Claude::Off, tr("Nothing is read")),
                    _ => (Claude::Off, tr("Reads your limits from Claude Code, never your account")),
                };
                let mut ways = vec![(tr("Off"), Claude::Off), (tr("App"), Claude::App), ("Claude Code", Claude::Code)];
                ways.retain(|w| w.1 != Claude::App || st.found.claude);
                l.choose("Claude", sub, &ways.into_iter().map(|(n, c)| (n.to_string(), now == c, Act::Claude(c))).collect::<Vec<_>>());
            }
            l.toggle("Codex", tr("Reads what it writes down on this PC"), cfg.ai.codex, |c| c.ai.codex ^= true);
            if st.found.antigravity_cli {
                l.toggle("Antigravity", tr("Reads your limits via Antigravity CLI (agy)"), cfg.ai.antigravity, |c| c.ai.antigravity ^= true);
            } else {
                l.button("Antigravity", tr("Install Antigravity CLI (agy) to detect your account limits"), tr("Copy"), Act::Copy("irm https://antigravity.google/cli/install.ps1 | iex".into()));
            }
            for (i, s) in cfg.ai.sources.iter().enumerate() {
                let name = if s.starts_with("https://") { short_url(s) } else { smooth_platform::util::file_stem(s) };
                let sub = match st.found.own.get(i) {
                    Some(0) => tr("No limits in there").to_string(),
                    Some(n) => plural(*n as u64, "account with limits", "accounts with limits"),
                    None => String::new(),
                };
                let gone = s.clone();
                l.button(&name, &sub, tr("Remove"), Act::Set(Rc::new(move |c| c.ai.sources.retain(|x| *x != gone))));
            }
            l.field(tr("Something else"), tr("A JSON file or an https:// address"), Field::Limits, "C:\\…\\limits.json");
            l.button(tr("Example of such a file"), tr("Any program or script can write one"), tr("Copy"), Act::Copy(EXAMPLE.into()));
            if !st.accounts.is_empty() {
                l.section(tr("Accounts"));
                for (p, seat) in st.accounts.iter().zip(seats(&cfg.ai, &st.accounts)) {
                    let used = p.main(cfg.ai.number, utc(st)).map_or(String::new(), |w| limit(&cfg.ai, w.used));
                    let sub = if p.maker == p.name { used } else { format!("{}, {used}", p.maker) };
                    let to = |s: Seat| -> Change {
                        let id = p.id.clone();
                        Rc::new(move |c: &mut Config| {
                            c.ai.accounts.insert(id.clone(), s);
                        })
                    };
                    l.pick(&p.name, &sub, &[(tr("On the bar"), Seat::Bar), (tr("In the panel"), Seat::Panel), (tr("Hidden"), Seat::Hidden)].map(|(n, s)| (n, seat == s, to(s))));
                }
            }
            l.section(tr("On the bar"));
            l.pick(
                tr("How much to show"),
                tr("A click always shows everything"),
                picks!(cfg.ai.detail, ai.detail; tr("Only rings") => Detail::Rings, tr("Numbers") => Detail::Numbers, tr("Names too") => Detail::Names),
            );
            l.pick(tr("Numbers and rings show"), "", picks!(cfg.ai.count, ai.count; tr("What is left") => Count::Left, tr("What is used") => Count::Used));
            l.pick(tr("Which limit"), "", picks!(cfg.ai.number, ai.number; tr("The most used") => Number::Fullest, tr("Session") => Number::Session, tr("Week") => Number::Week));
            let on = cfg.bar.order.contains(&Island::Ai);
            l.switch(tr("Show this island"), "", on, Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != Island::Ai) } else { c.bar.order.push(Island::Ai) })));
            l.section(tr("Notifications"));
            l.toggle(tr("Tell me about my limits"), tr("When one is nearly used up, and when it is back"), cfg.ai.warn, |c| c.ai.warn ^= true);
        }
        Page::Feeds => {
            l.section(tr("Weather"));
            match &cfg.weather.town {
                Some(t) => l.button(&t.name, &t.region, tr("Remove"), Act::Set(Rc::new(|c| c.weather.town = None))),
                None => {
                    l.field(tr("Town"), tr("Weather comes from Open-Meteo once you choose one"), Field::Town, tr("Search for a town"));
                    for t in st.towns.iter().take(6) {
                        l.button(&t.name, &t.region, tr("Choose"), Act::Town(t.clone()));
                    }
                }
            }
            l.pick(tr("Units"), "", picks!(cfg.weather.units, weather.units; "°C" => Units::Celsius, "°F" => Units::Fahrenheit));
            l.section(tr("Calendars"));
            for (i, u) in cfg.feeds.calendars.iter().enumerate() {
                l.button(
                    &short_url(u),
                    tr("Refreshes every half hour"),
                    tr("Remove"),
                    Act::Set(Rc::new(move |c| {
                        if i < c.feeds.calendars.len() {
                            c.feeds.calendars.remove(i);
                        }
                    })),
                );
            }
            l.field(tr("Add a calendar"), tr("Private .ics address from Google, Outlook or Apple"), Field::Calendar, "https://…");
            l.section(tr("Accounts"));
            l.field("GitHub", tr("Shows public contributions of this user"), Field::Github, tr("User name"));
        }
        Page::Privacy => {
            l.section(tr("What stays here"));
            l.note(tr("There is no account and no tracking. Notes, clipboard and screen time live in one folder on this PC and are never sent anywhere."));
            l.note(tr("Login codes are forgotten when Smooth closes, unless you pin one. Notifications are only read while the home panel, the pill or login codes need them."));
            l.toggle(tr("Remember what I copy"), tr("Passwords from password managers are always skipped"), cfg.feeds.clipboard, |c| c.feeds.clipboard ^= true);
            l.section(tr("What goes online"));
            l.note(tr("GitHub is asked for new versions, unless you switch that off. The rest only if you switch it on: weather (Open-Meteo), calendars at the addresses you add, public contributions from GitHub. Web searches open in your browser."));
            l.button(tr("Your data"), "", tr("Open folder"), Act::Url(smooth_platform::util::data_dir().to_string_lossy().into_owned()));
        }
        Page::About => {
            l.section("smooth-island");
            let u = &st.update;
            let title = format!("{} {}", tr("Version"), Version::own());
            let last = || u.looked.map_or(String::new(), |t| tr("looked at {}").replace("{}", &st.clock(minutes(t))));
            match (&u.stage, u.newer()) {
                (Stage::Fetching(_) | Stage::Ready, _) => drop(l.row(&title, tr("Fetching the new version"), 0.0)),
                (_, Some(r)) => l.button(&title, &tr("Smooth {} is here").replace("{}", &r.version.to_string()), tr("See what is new"), Act::Open(What::Update)),
                (Stage::Looking, _) => drop(l.row(&title, tr("Looking for a new version…"), 0.0)),
                (Stage::Failed(e), _) => l.button(&title, e, tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) if u.looked.is_some() => l.button(&title, &format!("{} · {}", tr("This is the newest version"), last()), tr("Look again"), Act::LookForUpdate),
                (Stage::Rest, None) => l.button(&title, "", tr("Look for a new one"), Act::LookForUpdate),
            }
            let g = &cfg.general;
            let asks = if g.auto_update { tr("Asks GitHub a few times a day") } else { tr("Asks GitHub a few times a day; nothing is installed by itself") };
            l.toggle(tr("Look for new versions"), asks, g.updates, |c| c.general.updates ^= true);
            if g.updates {
                l.toggle(tr("Install new versions by themselves"), tr("At a calm moment; a notification tells you"), g.auto_update, |c| c.general.auto_update ^= true);
            }
            l.note(tr("An alternative version of Smooth by fursonek and its contributors, with a Dynamic Island"));
            l.note(tr("Free software under the GPL 3.0 licence. An independent project, not connected with Microsoft."));
            l.button(tr("Quit"), tr("The Windows taskbar comes back at once"), tr("Quit"), Act::Quit);
        }
    }
}

/// Limits from anywhere, in the format of `usage::own`.
const EXAMPLE: &str = r#"{"name": "Budget", "windows": [{"label": "Tokens", "used": 40, "of": 200, "resets_at": "2027-02-01", "minutes": 43200}]}"#;

/// Official Sparkle project repository opened from the Sparkle themes card.
const SPARKLE_PROJECT_URL: &str = "https://github.com/lowserzeditexe-lab/Sparkle";

fn sparkle_colors_row(l: &mut List, selected: &[SparkleTheme]) {
    let r = l.place(108.0);
    if l.dry {
        return;
    }
    let c = l.ui.c;
    let q = r.inset(ROW_PAD - EDGE, 0.0);
    let title = tr("Sparkle themes");
    let count = format!("{} / 4", selected.len());
    let badge = rect(q.right() - 48.0, r.y + 10.0, 48.0, 22.0);
    l.ui.p.fill(badge, 11.0, c.well);
    l.ui.center(&count, badge, 11.5, 600, if selected.is_empty() { c.faint } else { c.text });
    let tw = l.ui.p.measure(title, 13.5, 400);
    l.ui.text(title, rect(q.x, r.y + 10.0, tw + 2.0, 20.0), 13.5, 400, c.text);

    // Redirect pill to the Sparkle project right beside the title.
    let link_label = tr("Sparkle project");
    let lw = l.ui.p.measure(link_label, 11.5, 600);
    let max_link_w = (badge.x - (q.x + tw + 10.0) - 10.0).max(0.0);
    let pill_w = (10.0 + 12.0 + 5.0 + lw + 6.0 + 9.0 + 9.0).min(max_link_w);
    if pill_w >= 48.0 {
        let link_r = rect(q.x + tw + 10.0, r.y + 9.0, pill_w, 22.0);
        l.ui.p.fill(link_r, 11.0, c.well);
        l.ui.p.stroke(link_r, 11.0, 1.0, c.accent.alpha(0.38));
        l.ui.p.icon(g::LINK, rect(link_r.x + 8.0, link_r.y, 12.0, link_r.h), 11.0, c.accent);
        let text_w = (pill_w - 42.0).max(0.0);
        l.ui.text(link_label, rect(link_r.x + 25.0, link_r.y, text_w, link_r.h), 11.5, 600, c.text);
        l.ui.p.arrow(link_r.right() - 12.0, link_r.cy(), 45.0, 3.6, 1.35, c.accent);
        let s = l.ui.spot(link_r, link_label, 11.0, Act::Url(SPARKLE_PROJECT_URL.into()));
        s.detail = SPARKLE_PROJECT_URL.into();
    }

    let sub = if selected.is_empty() { tr("Overrides dark and light with a Sparkle palette").to_string() } else { selected.iter().map(|t| tr(t.label())).collect::<Vec<_>>().join(" · ") };
    l.ui.text(&sub, rect(q.x, r.y + 32.0, q.w - 58.0, 18.0), 12.0, 400, c.faint);

    let bar = rect(q.x, r.y + 56.0, q.w, 34.0);
    l.ui.p.fill(bar, 11.0, c.well);
    let items = [SparkleTheme::None, SparkleTheme::Obsidian, SparkleTheme::Lapis, SparkleTheme::Amethyst, SparkleTheme::Scarlet];
    let cells = bar.inset(3.0, 3.0).columns(items.len(), 4.0);
    for (item, cell) in items.into_iter().zip(cells) {
        let on = if item == SparkleTheme::None { selected.is_empty() } else { selected.contains(&item) };
        let label = tr(item.label());
        if on {
            l.ui.p.fill(cell, 8.5, c.raised);
            let ring = item.swatch().unwrap_or(c.accent).alpha(0.88);
            l.ui.p.stroke(cell, 8.5, 1.25, ring);
        }
        let weight = if on { 600 } else { 400 };
        let fg = if on { c.text } else { c.dim };
        if let Some(sw) = item.swatch() {
            let dot = 9.0;
            let gap = 6.0;
            let tw = l.ui.p.measure(label, 12.5, weight).min(cell.w - dot - gap - 8.0).max(0.0);
            let total = dot + gap + tw;
            let x = cell.cx() - total / 2.0;
            l.ui.p.circle(x + dot / 2.0, cell.cy(), dot / 2.0, sw);
            l.ui.text(label, rect(x + dot + gap, cell.y, tw + 2.0, cell.h), 12.5, weight, fg);
        } else {
            l.ui.center(label, cell.inset(4.0, 0.0), 12.5, weight, fg);
        }
        let act = if item == SparkleTheme::None { Act::Set(Rc::new(|cfg| cfg.look.clear_sparkle())) } else { Act::Set(Rc::new(move |cfg| cfg.look.toggle_sparkle_color(item))) };
        let s = l.ui.spot(cell, label, 8.5, act);
        s.role = if item == SparkleTheme::None { Role::Radio(on) } else { Role::Toggle(on) };
        s.detail = title.into();
    }
}

fn sparkle_direction_row(l: &mut List, current: u16) {
    let r = l.place(92.0);
    if l.dry {
        return;
    }
    let c = l.ui.c;
    let q = r.inset(ROW_PAD - EDGE, 0.0);
    let title = tr("Direction");
    let dirs: [(u16, &str); 8] = [(0, tr("Up")), (45, tr("Up right")), (90, tr("Right")), (135, tr("Down right")), (180, tr("Down")), (225, tr("Down left")), (270, tr("Left")), (315, tr("Up left"))];
    let snapped = ((current + 22) / 45 * 45) % 360;
    let active_label = dirs.iter().find(|(d, _)| *d == snapped).map_or(tr("Right"), |(_, s)| *s);
    let lw = l.ui.p.measure(active_label, 12.5, 600) + 4.0;
    l.ui.text(title, rect(q.x, r.y + 10.0, q.w - lw - 12.0, 20.0), 13.5, 400, c.text);
    l.ui.text(active_label, rect(q.right() - lw, r.y + 10.0, lw, 20.0), 12.5, 600, c.accent);

    let bar = rect(q.x, r.y + 40.0, q.w, 34.0);
    l.ui.p.fill(bar, 11.0, c.well);
    let cells = bar.inset(3.0, 3.0).columns(dirs.len(), 4.0);
    for ((deg, label), cell) in dirs.into_iter().zip(cells) {
        let on = snapped == deg;
        if on {
            l.ui.p.fill(cell, 8.5, c.raised);
            l.ui.p.stroke(cell, 8.5, 1.25, c.accent.alpha(0.85));
        }
        l.ui.p.arrow(cell.cx(), cell.cy(), deg as f32, 6.2, if on { 1.8 } else { 1.45 }, if on { c.text } else { c.dim });
        let s = l.ui.spot(cell, label, 8.5, Act::Set(Rc::new(move |cfg| cfg.look.sparkle_direction = deg)));
        s.role = Role::Radio(on);
        s.detail = title.into();
    }
}

fn accent(l: &mut List) {
    let st = l.ui.st;
    let cur = st.cfg.look.accent.clone();
    let Some(q) = l.row(tr("Accent"), tr("Automatic follows the wallpaper"), 321.0) else { return };
    let c = l.ui.c;
    let choices = ["", "windows", "#7aa2f7", "#a78bfa", "#f472b6", "#fb7185", "#fb923c", "#facc15", "#4ade80", "#2dd4bf"];
    let mut x = q.right();
    for hex in choices.iter().rev() {
        let r = rect(x - 28.0, q.cy() - 13.0, 26.0, 26.0);
        x -= 31.0;
        let letter = match *hex {
            "" => "A",
            "windows" => "W",
            _ => "",
        };
        let own = st.look.accent.filter(|_| *hex == "windows").map(|c| smooth_core::color::readable(smooth_core::color::rgb(c)));
        let auto_col = st.cfg.look.sparkle_default_accent().unwrap_or(st.accent);
        let col = own.or(smooth_core::color::Color::parse(hex)).unwrap_or(auto_col);
        l.ui.p.circle(r.cx(), r.cy(), 10.0, col);
        if !letter.is_empty() {
            l.ui.center(letter, r, 11.0, 600, smooth_core::color::rgb(0x101014));
        }
        if *hex == cur {
            l.ui.p.ring(r.cx(), r.cy(), 12.6, 1.8, 1.0, c.text, c.text);
        }
        let v = hex.to_string();
        let name = match *hex {
            "" => tr("Automatic"),
            "windows" => tr("As in Windows"),
            _ => hex,
        };
        l.ui.spot(r, name, 13.0, Act::Set(Rc::new(move |c| c.look.accent = v.clone()))).role = Role::Radio(*hex == cur);
    }
}

fn short_url(u: &str) -> String {
    let host = u.split("//").nth(1).unwrap_or(u).split('/').next().unwrap_or(u);
    format!("{host}/…")
}
