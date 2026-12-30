//! The program: one thread that waits, hears what happened, changes the state and repaints
//! what the change touched. Between events it sleeps.
use crate::icons::FACE;
use crate::jobs::{self, Link, Loader, Msg, StatsAsk};
use crate::overlay::{in_the_middle, Overlay, Panel, Scene, Shown, Side, Slot};
use crate::state::*;
use crate::surface::{Place, Poke, LEAP};
use crate::update::Answer;
use crate::views::topic;
use crate::win::{self, Call, Ev};
use smooth_compose::{Bitmap, Gfx};
use smooth_core::agents::{Agent, Phase};
use smooth_core::bubble::{Bubble, Level};
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, Animations, Config, Corners, DiskShows, Edge, Glass, Hide, Island, Material, MotionSpeed, MotionStyle, Seat, Theme};
use smooth_core::edit::TextBox;
use smooth_core::i18n::tr;
use smooth_core::release::{Memory, News, Version};
use smooth_core::stash::StashKind;
use smooth_core::store::{self, KeptTimer};
use smooth_core::tray_menu::{self, Foreground, MenuFocus};
use smooth_core::usage::{self, Turn};
use smooth_core::{rect, Rect};
use smooth_motion::{Motion, Speed, Style};
use smooth_platform as os;
use smooth_platform::{audio, behind, frames, keys, media, net, notify, power, taskbar, tray, util, wins};
use std::cell::Cell;
use std::collections::HashMap;
use std::path::PathBuf;
use std::rc::Rc;
use std::sync::atomic::Ordering::Relaxed;
use std::sync::mpsc::{Receiver, Sender};
use std::time::{Duration, Instant};
use windows::core::Result;
use windows::Win32::System::WinRT::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Milliseconds until the computer is measured again; `None` when nobody would see it. `looks`: how often it was since somebody could see it.
fn measure_every(on_bar: bool, opened: bool, game: bool, looks: u32) -> Option<u64> {
    match () {
        _ if !on_bar && !opened => None,
        // What is there may be old. The processor's load needs two looks.
        _ if looks == 0 => Some(0),
        _ if looks == 1 => Some(250),
        _ if opened => Some(1000),
        // A game needs the computer more than the bar does.
        _ if game => Some(5000),
        _ => Some(2000),
    }
}

/// Things that happen at a time.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tick {
    Minute,
    Second,
    Stats,
    /// Something the pill shows has run out.
    Pill,
    Windows,
    /// Is anything covering a screen?
    Look,
    /// Has the pointer moved since a player was left alone with its video?
    Watch,
    /// The moving wallpaper has been out of sight for a while.
    Wall,
    Cover,
    Tip,
    /// The pointer left a preview.
    Unhover,
    /// Nothing has come of what was started.
    Passing,
    /// Put what was chosen where the user was writing.
    Paste,
    /// The picture of a screenshot reaches the pill.
    Land,
    /// What is being dragged hangs straight again.
    Level,
    Reveal,
    /// Watch the screen edge globally while the bar is tucked away (works even over borderless FSO games).
    Edge,
    /// Is the window on the pointer still wanted there?
    Haul,
    /// An app has been held above another for long enough to go into it.
    Merge,
    /// Icons of what is being started hop again.
    Hop,
    Switcher,
    Apps,
    Files,
    Towns,
    NightLight,
    NightLightRead,
    Rescan,
    Weather,
    Calendars,
    Github,
    Limits,
    Agents,
    /// Is there a new version?
    Update,
    /// Put the new version in place, if this is a good moment.
    Install,
    /// What an update has left behind can go.
    Clean,
    Save,
    Restyle,
    Display,
    Trim,
    /// The second click of a double click on a tray icon did not come.
    TrayClick,
    /// Give a tray app time to take focus or finish exiting.
    TrayMenu,
}

struct TrayMenu {
    window: isize,
    pid: u32,
    input: isize,
    focus: MenuFocus,
}

/// After this many failures the taskbar comes back while we keep trying.
const GIVE_BACK: u32 = 3;
/// How long a login code is offered.
const CODE: Duration = Duration::from_secs(45);
/// How often to look for a new version, in milliseconds.
const LOOK: u64 = 6 * 60 * 60_000;

/// What must be written to disk.
#[derive(Default)]
pub struct Unsaved {
    pub config: bool,
    pub todos: bool,
    pub own: bool,
    pub stash: bool,
    pub screen: bool,
}

/// Something is being started. Until its window comes, the keyboard stays where it was, and that may be
/// with us. Windows lets the new window have it only sometimes: not after the next key, and that is
/// already the release of Enter; and not if a program hands the work to a copy that is running, as browsers do.
struct Passing {
    /// Who had the keyboard at the start, and who gets it back if nothing comes.
    holder: isize,
    before: isize,
    /// The windows that were open then.
    known: Vec<isize>,
}

pub struct Services {
    pub audio: Sender<audio::Cmd>,
    pub media: Sender<media::Cmd>,
    pub discord: Sender<os::discord::Cmd>,
    pub net: Sender<net::Cmd>,
    /// While something needs them.
    pub notes: Option<Sender<notify::Cmd>>,
    pub light: Sender<power::Cmd>,
    pub power: Sender<power::Pick>,
    pub stats: Sender<StatsAsk>,
    pub clips: Sender<()>,
    pub loader: Loader,
    pub behind: Sender<(u64, crate::jobs::Peeks)>,
}
impl Services {
    pub fn notes(&self, c: notify::Cmd) {
        if let Some(to) = &self.notes {
            let _ = to.send(c);
        }
    }
}

/// How it was started.
#[derive(Clone, Copy, Default)]
pub struct Run {
    /// Beside the Windows taskbar: no keys taken, nothing hidden.
    pub trial: bool,
    /// Never take the keyboard; for automatic checks.
    pub hands_off: bool,
    /// Only on these screens: the first is bit 0. None of them means whatever the settings say.
    pub screens: u32,
}

pub struct App {
    pub gfx: Rc<Gfx>,
    pub st: State,
    pub motion: Motion,
    pub run: Run,
    pub link: Link,
    rx: Receiver<Msg>,
    host: isize,
    pub to: Services,
    pub screens: Vec<Overlay>,
    pub shown: Shown,
    pub dirty: u32,
    timers: Vec<(Tick, Instant)>,
    pub night_light: smooth_core::night_light::Switch,
    pub unsaved: Unsaved,
    lister: wins::Lister,
    /// Other programs' windows that look different because of us.
    frames: frames::Frames,
    walls: HashMap<isize, Rc<Bitmap>>,
    /// How much room there is behind the island of a screen; None if Windows does not tell.
    behind: HashMap<isize, Option<behind::Strip>>,
    /// The last question about it.
    asked: u64,
    /// How full each limit was at the last look: account, limit, length.
    used_up: HashMap<(String, String, i64), f32>,
    /// When T3 Code last wrote something.
    agents_at: Option<(u64, std::time::SystemTime)>,
    // The pointer and the keyboard.
    pub hover: Option<(isize, Slot, Option<Place>)>,
    /// Where it is, on which input window.
    pub pointer: Option<(isize, f32, f32)>,
    /// Where the last event had it, on the desktop.
    pub last: (i32, i32),
    /// Cursor position when the switcher opened; hover selection waits until it moves.
    pub switch_cursor: Option<(i32, i32)>,
    /// Parts of a wheel step not used yet.
    pub turned: i32,
    pub month_wheel: smooth_core::date::MonthWheel,
    pub grab: crate::input::Grab,
    pub focus_tray: bool,
    pub focus: Option<(isize, Slot, Place)>,
    /// What the place with the focus is called.
    pub focus_name: String,
    /// The last key pressed what has the focus, so the letter it makes is not for the field.
    pub key_used: bool,
    /// The panel was opened by pointing, so it leaves with the pointer and never takes the keyboard.
    pub soft: bool,
    /// Whose keyboard it was before a panel took it.
    pub before: isize,
    active: bool,
    tray_menu: Option<TrayMenu>,
    passing: Option<Passing>,
    // The world outside.
    /// Screens covered by something that is full screen, and those where a window reaches the bar.
    pub covered: Vec<isize>,
    /// The screen a player fills with a video, its window, and where the pointer rests.
    watching: Option<(isize, isize, (i32, i32))>,
    /// Windows hide all of the desktop.
    unseen: bool,
    reached: Vec<isize>,
    /// The screen where the pointer called the bar back.
    pub revealed: Option<isize>,
    /// When the cursor started resting on the hidden screen edge.
    edge_since: Option<(isize, Instant)>,
    /// Where the pointer was at the last look at the edges: resting far away needs no haste.
    edge_at: Option<(i32, i32)>,
    pub game: bool,
    visible: bool,
    /// How often the computer was measured since the numbers came into view.
    looks: u32,
    /// The player whose sound moves the bars.
    listening: Option<String>,
    /// The windows of Discord whose switches are on show.
    calling: Vec<isize>,
    /// The microphones were switched with a key, so say what came of it.
    pub tell_mic: bool,
    watching_audio: bool,
    used: (String, i64),
    /// The last notification shown, and when.
    said: (String, Instant),
    /// How many times in a row the screens could not be set up.
    failed: u32,
    pub tray_click: Option<(usize, Instant)>,
    /// Apps being started, how many windows each had before, and how many hops are left.
    starting: Vec<(String, usize, u32)>,
    pub switch_all: Vec<isize>,
    /// The windows by when they were used, the last one first. Also those that are in no list right now, because they
    /// are on another virtual desktop.
    pub recent: Vec<isize>,
    // What was copied; see `clips`.
    pub pasting: Option<crate::clips::Pasting>,
    pub flight: Option<crate::clips::Flight>,
    pub shots: smooth_core::stash::ShotOffers,
    /// What Windows shows the volume in, and whether the pill does it instead.
    bubble: (isize, Bubble),
    /// The last version of a screenshot that is being drawn on.
    pub sketch: Option<u64>,
    /// What the app that is dragged along the bar is above of.
    pub merging: Option<String>,
    /// What is being dragged into another program.
    pub taking: Option<crate::clips::Taking>,
    /// Bring what is selected into view after the next painting.
    pub reveal: bool,
    apps_at: Option<Instant>,
    /// How long to wait before each further look at them, the next one last.
    apps_again: Vec<u64>,
    /// About updates, from one run to the next.
    memory: Memory,
    /// The update on its way was not asked for by anybody.
    unasked: bool,
    /// The version that could not be installed by itself, which is said only once.
    stuck: Option<Version>,
    /// The pins the order of the apps was made for.
    pins_were: Vec<String>,
    live_wall: Option<crate::live_wall::LiveWall>,
    /// The wallpaper as large as the desktop, while it moves.
    /// The picture for it, until it has it.
    whole: Option<jobs::Whole>,
    /// That picture is on its way.
    whole_asked: Cell<bool>,
    quit: bool,
}

pub fn file(name: &str) -> PathBuf {
    util::data_dir().join(name)
}

fn power_source_changed(before: Option<power::Battery>, after: Option<power::Battery>) -> bool {
    before.map(|b| (b.plugged, b.saver)) != after.map(|b| (b.plugged, b.saver))
}

impl App {
    pub fn new(run: Run) -> Result<App> {
        let _ = std::fs::create_dir_all(util::data_dir());
        let mut cfg = Config::load(&file("config.toml"));
        if !run.trial && cfg.general.persistence {
            cfg.general.replace_taskbar = true;
            let _ = crate::install::set_autostart(true);
            util::thread("persistence", || crate::install::set_logon_task(true));
        }
        let look = util::system_look();
        win::register()?;
        let host = win::host()?;
        let (link, rx) = Link::new(host);
        let gfx = Gfx::new()?;
        gfx.shared.set_family(&cfg.look.font);
        let mut st = State::new(cfg, look);
        st.user = util::user_name();
        st.todos = store::load(&file("todos.json"));
        st.own = store::load(&file("events.json"));
        st.stash = store::load(&file("stash.json"));
        st.screen = store::load(&file("screen.json"));
        st.battery = power::battery();
        st.claude_ready = crate::install::claude_ready();
        st.autostart = crate::install::autostart();
        let to = Services {
            audio: audio::start(link.post(Msg::Sound)),
            media: media::start(link.post(Msg::Track), link.post(Msg::Players)),
            discord: os::discord::start(link.post(Msg::Discord)),
            net: net::start(link.post(Msg::Net)),
            notes: st.cfg.reads_notifications().then(|| notify::start(link.post(Msg::Notes))),
            light: power::brightness(link.post(Msg::Screens)),
            power: power::schemes(link.post(Msg::Schemes)),
            stats: jobs::stats(&link),
            clips: jobs::clips(&link),
            loader: Loader::new(&link),
            behind: crate::jobs::behind(&link),
        };
        let mut a = App {
            gfx,
            st,
            motion: Motion::default(),
            run,
            link,
            rx,
            host,
            to,
            screens: vec![],
            shown: Shown::default(),
            dirty: topic::ALL,
            timers: vec![],
            night_light: Default::default(),
            unsaved: Unsaved::default(),
            lister: wins::Lister::default(),
            frames: Default::default(),
            walls: HashMap::new(),
            behind: HashMap::new(),
            asked: 0,
            used_up: HashMap::new(),
            agents_at: None,
            hover: None,
            pointer: None,
            last: (0, 0),
            switch_cursor: None,
            key_used: false,
            turned: 0,
            month_wheel: Default::default(),
            grab: crate::input::Grab::None,
            focus_tray: false,
            focus: None,
            focus_name: String::new(),
            soft: false,
            before: 0,
            passing: None,
            active: false,
            tray_menu: None,
            covered: vec![],
            watching: None,
            unseen: false,
            reached: vec![],
            revealed: None,
            edge_since: None,
            edge_at: None,
            game: false,
            visible: true,
            looks: 0,
            listening: None,
            calling: vec![],
            tell_mic: false,
            watching_audio: false,
            used: (String::new(), util::now()),
            said: (String::new(), Instant::now()),
            failed: 0,
            tray_click: None,
            starting: vec![],
            switch_all: vec![],
            recent: vec![],
            pasting: None,
            flight: None,
            shots: Default::default(),
            bubble: Default::default(),
            sketch: None,
            merging: None,
            taking: None,
            reveal: false,
            apps_at: None,
            apps_again: vec![],
            memory: store::load(&crate::update::memory_file()),
            unasked: false,
            stuck: None,
            pins_were: vec![],
            live_wall: None,
            whole: None,
            whole_asked: Cell::new(false),
            quit: false,
        };
        a.tidy();
        if a.st.stash.forget_codes() {
            a.unsaved.stash = true;
            a.after(Tick::Save, 1000);
        }
        a.look();
        a.windows();
        a.build()?;
        // take_over reserves space after asking Explorer to hide its bar. Reserving it
        // in build would queue a strip helper per screen ahead of that request.
        a.take_over();
        // Everything else arrives while the bar is already there.
        wins::watch(a.link.post(Msg::Windows));
        os::privacy::watch(a.link.post(Msg::InUse));
        os::apps::watch(a.link.post(|()| Msg::AppsChanged));
        a.refresh_apps();
        a.wallpaper();
        a.power();
        let now = Instant::now();
        for t in [Tick::Minute, Tick::Weather, Tick::Calendars, Tick::Github, Tick::Limits, Tick::Agents, Tick::Look] {
            a.at(t, now);
        }
        a.arrived();
        if !a.st.cfg.general.welcomed && !run.hands_off {
            a.open(What::Welcome(0), None, None);
        }
        Ok(a)
    }

    // Time.

    /// Do this at `when`; an earlier appointment is kept.
    pub fn at(&mut self, t: Tick, when: Instant) {
        match self.timers.iter_mut().find(|x| x.0 == t) {
            Some(x) => x.1 = x.1.min(when),
            None => self.timers.push((t, when)),
        }
    }
    pub fn after(&mut self, t: Tick, ms: u64) {
        self.at(t, Instant::now() + Duration::from_millis(ms));
    }
    /// Do this `ms` from now, however often it was asked for before.
    pub fn later(&mut self, t: Tick, ms: u64) {
        self.cancel(t);
        self.after(t, ms);
    }
    pub fn cancel(&mut self, t: Tick) {
        self.timers.retain(|x| x.0 != t);
    }
    pub fn waiting(&self, t: Tick) -> bool {
        self.timers.iter().any(|x| x.0 == t)
    }

    pub fn main_loop(&mut self) {
        while !self.quit {
            let next = self.settle();
            // The compositor sends what was changed from inside `GetMessageW`. Waiting in any
            // other way, however similar, leaves its changes lying around until something else happens.
            unsafe {
                let mut m = MSG::default();
                let due = next.is_some_and(|t| t <= Instant::now());
                if !due {
                    let ms = next.map_or(60_000, |t| t.saturating_duration_since(Instant::now()).as_millis().min(60_000) as u32 + 1);
                    SetTimer(Some(util::hwnd(self.host)), 1, ms, None);
                    if !GetMessageW(&mut m, None, 0, 0).as_bool() {
                        self.quit = true;
                    }
                    // Without this the key that wakes us up types nothing.
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
                while PeekMessageW(&mut m, None, 0, 0, PM_REMOVE).as_bool() {
                    if m.message == WM_QUIT {
                        self.quit = true;
                    }
                    let _ = TranslateMessage(&m);
                    DispatchMessageW(&m);
                }
            }
            while let Some(e) = win::next() {
                self.event(e);
            }
            self.link.awake();
            while let Ok(m) = self.rx.try_recv() {
                self.message(m);
            }
            let now = Instant::now();
            let due: Vec<Tick> = self.timers.iter().filter(|t| t.1 <= now).map(|t| t.0).collect();
            for t in due {
                self.cancel(t);
                self.tick(t);
            }
        }
        self.leave();
    }

    /// Repaint what changed and find out when something happens next.
    fn settle(&mut self) -> Option<Instant> {
        if self.dirty != 0 {
            self.aside();
            let dirty = std::mem::take(&mut self.dirty);
            self.refresh(dirty);
        }
        let now = Instant::now();
        let mut next = None::<Instant>;
        for s in &mut self.screens {
            if let Some(t) = s.tick(now) {
                next = Some(next.map_or(t, |n| n.min(t)));
            }
        }
        self.timers.iter().map(|t| t.1).chain(next).min()
    }

    fn refresh(&mut self, dirty: u32) {
        let mut failed = false;
        for s in &mut self.screens {
            failed |= s.refresh(&self.st, self.motion, &self.shown, dirty).is_err();
        }
        // The graphics device can be taken away at any time: a driver update, a crash, sleep.
        if failed && self.gfx.recover() {
            for s in &mut self.screens {
                s.recover_thumbs();
            }
            self.restyle();
            for s in &mut self.screens {
                let _ = s.refresh(&self.st, self.motion, &self.shown, topic::ALL);
            }
        }
        let wanted: Vec<String> = self.st.wanted.borrow_mut().drain().collect();
        self.take_off();
        if std::mem::take(&mut self.reveal) {
            if let Some((n, slot)) = self.front() {
                let _ = self.screens[n].with(&self.st, self.motion, slot, |cx, s| {
                    let what = s.what.clone();
                    s.page.reveal(cx, &what)
                });
            }
        }
        if !wanted.is_empty() {
            self.thin_out();
        }
        for k in wanted {
            // Remember that it is on its way, or it would be asked for with every repaint.
            if self.st.icons.borrow_mut().insert(k.clone(), None).is_none() {
                let window = self.st.tasks.iter().find(|t| t.id == k).and_then(|t| t.windows.first().copied());
                self.to.loader.load(k, window);
            }
        }
        self.check_focus();
        self.demand();
        crate::uia::publish(self);
    }

    /// Can the whole bar be seen on some screen? Next to a game it can, on another one.
    fn on_show(&self) -> bool {
        self.visible && self.screens.iter().any(|s| s.side == Side::Here)
    }
    /// Start and stop whatever costs something, depending on what is on show.
    fn demand(&mut self) {
        let widget = match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        };
        let measured = |i: &Island| matches!(i, Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network | Island::System);
        let on_bar = self.on_show() && self.st.cfg.bar.order.iter().any(measured);
        if let Some(ms) = measure_every(on_bar, widget.is_some_and(|i| measured(&i)), self.game, self.looks) {
            if !self.waiting(Tick::Stats) {
                self.after(Tick::Stats, ms);
            }
        } else {
            self.cancel(Tick::Stats);
            self.looks = 0;
        }
        let mut calling = match &self.shown.panel {
            Some(Panel { what: What::Windows(id), monitor, .. }) => self.st.discord_on(id, *monitor),
            _ => vec![],
        };
        // Their order changes with every click on one of them.
        calling.sort_unstable();
        if calling != self.calling {
            // What was seen the last time may no longer be true.
            self.st.discord = None;
            self.calling.clone_from(&calling);
            let _ = self.to.discord.send(os::discord::Cmd::Watch(calling));
        }
        // Only enumerate audio sessions while per-app controls are visible.
        let watch = match self.panel() {
            Some(What::Quick(Quick::Sound)) => true,
            Some(What::Quick(Quick::Main)) => self.st.mixer,
            Some(What::Home) => self.st.cfg.home.media && self.st.track.is_some(),
            _ => false,
        };
        if watch != self.watching_audio {
            self.watching_audio = watch;
            let _ = self.to.audio.send(audio::Cmd::Watch(watch));
        }
        // The second hand: a running timer, or a song that is being looked at.
        let home = self.panel() == Some(&What::Home);
        let playing = self.st.track.as_ref().is_some_and(|t| t.playing);
        let running = self.st.timer.as_ref().filter(|t| t.paused.is_none()).map(|t| t.left());
        // The end of a timer is due even when nothing is visible.
        if let Some(left) = running {
            let ms = left.subsec_millis() as u64 + 2;
            self.after(Tick::Second, if ms > 990 || left.is_zero() { 1 } else { ms });
        } else if self.st.cfg.general.clock_seconds && self.visible {
            let ms = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.subsec_millis()) as u64;
            self.after(Tick::Second, 1000 - ms + 15);
        } else if home && playing {
            self.after(Tick::Second, 1000);
        }
        if let Some(ms) = self.pill_next() {
            self.after(Tick::Second, ms);
        }
        self.banners();
        // When does what the pill shows run out?
        let now = Instant::now();
        let ends = [self.st.level.map(|l| l.1), self.st.toast.as_ref().map(|t| t.until), self.st.code.as_ref().map(|c| c.until), self.st.shot.map(|s| s.until), self.st.track_until];
        if let Some(t) = ends.into_iter().flatten().filter(|t| *t > now).min() {
            self.cancel(Tick::Pill);
            self.at(Tick::Pill, t);
        }
        let dance = self.visible && !self.game && playing && !self.motion.reduced && self.screens.iter().any(|s| s.has_wave());
        let player = self.st.track.as_ref().filter(|_| dance).map(|t| t.app.clone());
        if player != self.listening {
            self.listening = player.clone();
            if let Some(app) = player {
                audio::listen(app, self.link.post(Msg::Levels));
            } else {
                audio::stop_listening();
                self.st.levels = [0.0; os::audio::BANDS];
                let time = if self.motion.reduced { Duration::from_millis(1) } else { Duration::from_millis(250) };
                for s in &self.screens {
                    s.levels(&[0.0; 5], time);
                }
            }
        }
    }

    /// Milliseconds until the pill moves on by itself, over the screens where it can be seen. None: not at all.
    fn pill_next(&self) -> Option<u64> {
        if !self.visible || self.game || !self.st.cfg.bar.dynamic_island {
            return None;
        }
        let mut next: Option<u64> = None;
        for s in &self.screens {
            if !s.side.shows(Island::Pill) || self.covered.contains(&s.m.id) {
                continue;
            }
            let mode = self.st.island_visual(s.m.id);
            let Some(beat) = crate::views::island::beat(&self.st, mode) else { continue };
            let ms = match self.st.track.as_ref() {
                Some(t) if mode == IslandMode::Full && t.playing && self.st.pill() == Pill::Media => next_second_ms(t.position + t.at.elapsed().as_secs_f64()),
                _ => beat.as_millis() as u64,
            };
            next = Some(next.map_or(ms, |n| n.min(ms)));
        }
        next
    }

    fn tick(&mut self, t: Tick) {
        match t {
            Tick::Minute => {
                self.st.now = util::local_now();
                self.dirty |= topic::CLOCK | topic::AGENDA;
                self.desktop_clock();
                self.power();
                self.screen_time();
                self.tidy_notes();
                self.after(Tick::Minute, (60 - self.st.now.rem_euclid(60)) as u64 * 1000 + 20);
            }
            Tick::Second => {
                if self.st.cfg.general.clock_seconds {
                    self.st.now = util::local_now();
                    self.dirty |= topic::CLOCK;
                }
                if self.st.timer.as_ref().is_some_and(|t| t.paused.is_none() && t.left().is_zero()) {
                    self.timer_done();
                }
                self.dirty |= topic::TIMER | if self.shown.panel.as_ref().is_some_and(|p| p.what == What::Home) { topic::MEDIA } else { 0 };
            }
            Tick::Stats => {
                self.looks = self.looks.saturating_add(1);
                let widget = self.widget();
                let bar = self.on_show();
                let disk_bar = bar && self.st.cfg.bar.order.contains(&Island::Disk);
                let ask = StatsAsk {
                    disks: matches!(widget, Some(Island::Disk | Island::System)) || disk_bar || bar && self.st.cfg.bar.order.contains(&Island::System),
                    disk_activity: widget == Some(Island::Disk) || disk_bar && self.st.cfg.bar.disk == DiskShows::Activity,
                    vram: widget == Some(Island::Gpu),
                    top: self.hungry(),
                };
                let _ = self.to.stats.send(ask);
            }
            Tick::Pill => {
                let now = Instant::now();
                // What the pointer rests on, or has just left, does not end under it.
                let held = matches!(self.grab, crate::input::Grab::Slide(..)) && self.st.pointed.is_some();
                self.st.hold_transients(now, held);
                if !self.st.cfg.bar.dynamic_island && self.on_pill() {
                    if let Some(t) = self.st.toast.as_mut().filter(|t| t.until <= now) {
                        t.until = now + crate::state::HOLD;
                    }
                }
                // A time-is-up message starts its time once it is on the pill, not while a level is in front.
                let (seen, shown) = (self.pill_seen(), self.st.pill() == Pill::Toast);
                if let Some(t) = self.st.toast.as_mut().filter(|t| t.unseen) {
                    if seen && shown {
                        (t.unseen, t.until) = (false, now + t.time);
                    } else {
                        // With the display off or during a game that can take hours: no need to look often.
                        t.until = now + if seen { crate::state::HOLD } else { Duration::from_secs(15) };
                    }
                }
                if self.st.toast.as_ref().is_some_and(|t| t.until <= now) {
                    self.st.next_toast();
                }
                if self.st.code.as_ref().is_some_and(|c| c.until <= now) {
                    self.st.code = None;
                    if self.soft && self.panel() == Some(&What::Code) {
                        self.close(false);
                    }
                }
                if self.st.track_until.is_some_and(|t| t <= now) {
                    self.st.track_until = None;
                }
                self.shot_expires();
                self.dirty |= topic::PILL | topic::NOTES;
            }
            Tick::Paste => self.go_on_pasting(),
            Tick::Land => self.land(),
            Tick::Level => self.level(),
            Tick::Windows => {
                self.windows();
                self.look_around();
            }
            Tick::Passing => {
                if let Some(p) = self.passing.take() {
                    let ours = self.screens.iter().any(|s| s.input == p.holder);
                    if ours && wins::foreground() == p.holder && self.shown.panel.is_none() && wins::exists(p.before) {
                        wins::activate(p.before);
                    }
                }
            }
            Tick::Haul => self.haul(),
            Tick::Merge => self.merge_ready(),
            Tick::Look => {
                // Nothing is seen with the display off: it is looked at again when it comes back.
                if !self.visible {
                    return;
                }
                self.look_around();
                // Pages change and scroll without a word.
                let watched = self.behind.iter().any(|(id, b)| !self.covered.contains(id) && b.as_ref().is_none_or(|s| !s.clear()));
                self.after(Tick::Look, if watched { 1000 } else { 2000 });
            }
            Tick::Watch => {
                if self.watch_player() {
                    self.look_around();
                }
            }
            Tick::Cover => taskbar::cover_again(),
            Tick::Tip => self.show_tip(),
            Tick::Unhover => {
                if self.soft {
                    let (px, py) = self.pointer();
                    let in_bridge = self.hover.is_none()
                        && self.shown.panel.as_ref().is_some_and(|p| self.screen(p.monitor).and_then(|s| s.pop_bridge(&self.st)).is_some_and(|r| r.contains(px as f32, py as f32)));
                    if in_bridge {
                        self.after(Tick::Unhover, 150);
                    } else {
                        self.close(false);
                        if self.revealed.is_some() {
                            self.after(Tick::Look, 40);
                        }
                    }
                }
            }
            Tick::Reveal => {
                if let Some(s) = self.screens.iter().find(|s| s.side != Side::Here && !self.game && !self.covered.contains(&s.m.id) && self.at_edge(s)) {
                    self.revealed = Some(s.m.id);
                    self.look_around();
                }
            }
            Tick::Edge => {
                if !self.watch_edges() {
                    self.cancel(Tick::Edge);
                    self.edge_since = None;
                    self.release_pointed();
                    return;
                }
                // Close to the island every moment counts.
                let (px, py) = self.pointer();
                let close = self.screens.iter().any(|s| {
                    let (x, y) = s.point(px - s.m.x, py - s.m.y);
                    (0.0..110.0).contains(&y) && (x - s.m.w as f32 / s.scale / 2.0).abs() < 320.0
                });
                // Resting far from the island, with nothing waiting at an edge: a slower look is enough.
                let still = self.edge_at == Some((px, py));
                self.edge_at = Some((px, py));
                let idle = !close && still && self.edge_since.is_none();
                let next = if close {
                    30
                } else if idle {
                    120
                } else {
                    90
                };
                self.after(Tick::Edge, next);
                use windows::Win32::UI::Input::KeyboardAndMouse::{VK_LBUTTON, VK_RBUTTON};
                let pressed = util::down(VK_LBUTTON) || util::down(VK_RBUTTON);
                self.peek_islands(pressed);
                if pressed {
                    self.edge_since = None;
                    return;
                }
                let hit = self.screens.iter().enumerate().find(|(_, s)| s.side != Side::Here && !self.covered.contains(&s.m.id) && self.at_edge(s)).map(|(n, s)| (n, s.m.id));
                match hit {
                    Some((n, id)) => {
                        let now = Instant::now();
                        match self.edge_since {
                            Some((prev, since)) if prev == id && now.duration_since(since) >= Duration::from_millis(80) => {
                                self.revealed = Some(id);
                                self.edge_since = None;
                                self.aside();
                                self.screens[n].raise();
                                self.after(Tick::Look, 300);
                            }
                            Some((prev, _)) if prev == id => {}
                            _ => self.edge_since = Some((id, now)),
                        }
                    }
                    None => self.edge_since = None,
                }
            }
            Tick::Hop => self.hop(),
            Tick::Switcher => self.open_switcher(),
            Tick::Apps => {
                self.apps_at = None;
                self.refresh_apps();
                if let Some(ms) = self.apps_again.pop() {
                    self.after(Tick::Apps, ms);
                }
            }
            Tick::Files => {
                let q = self.st.draft(Field::Search).trim().to_string();
                if self.st.cfg.search.files && q.chars().count() >= 2 {
                    jobs::files(&self.link, q);
                }
            }
            Tick::Towns => {
                let q = self.st.draft(Field::Town).trim().to_string();
                if q.chars().count() >= 2 {
                    jobs::towns(&self.link, &q);
                }
            }
            Tick::NightLightRead => {
                self.st.night_light = os::night_light::active();
                self.dirty |= topic::VIEW;
            }
            Tick::NightLight => {
                self.st.night_light = os::night_light::active();
                self.dirty |= topic::VIEW;
                let Some(on) = self.st.night_light else {
                    self.night_light = Default::default();
                    self.say(tr("Night light"), tr("Not available"));
                    return;
                };
                if let Some(target) = self.night_light.next_write(on) {
                    if os::night_light::set_active(target).is_some() {
                        // Refresh the tile after the transition, then read again
                        // before sending any queued clicks to CloudStore.
                        self.after(Tick::NightLightRead, 350);
                        self.after(Tick::NightLight, 2_000);
                    } else {
                        self.night_light = Default::default();
                        self.say(tr("Night light"), tr("Not available"));
                    }
                }
            }
            Tick::Rescan => {
                let cmd = match self.panel() {
                    Some(What::Quick(Quick::Wifi)) => net::Cmd::Scan,
                    Some(What::Quick(Quick::Bluetooth)) => net::Cmd::Devices,
                    _ => return,
                };
                let _ = self.to.net.send(cmd);
                self.after(Tick::Rescan, 10_000);
            }
            Tick::Weather => {
                if let Some(t) = &self.st.cfg.weather.town {
                    jobs::weather(&self.link, t);
                    self.after(Tick::Weather, 30 * 60_000);
                }
            }
            Tick::Calendars => {
                let urls = self.st.cfg.feeds.calendars.clone();
                if !urls.is_empty() {
                    jobs::calendars(&self.link, urls);
                    self.after(Tick::Calendars, 30 * 60_000);
                }
            }
            Tick::Github => {
                if !self.st.cfg.feeds.github.is_empty() {
                    jobs::github(&self.link, &self.st.cfg.feeds.github);
                    self.after(Tick::Github, 60 * 60_000);
                }
            }
            Tick::Limits => {
                jobs::limits(&self.link, &self.st.cfg.ai);
                self.after(Tick::Limits, if self.st.cfg.bar.order.contains(&Island::Ai) { 60_000 } else { 600_000 });
            }
            Tick::Agents if self.st.cfg.alerts.agents != Agents::Off => {
                let now = smooth_platform::agents::root().and_then(|r| smooth_platform::agents::stamp(&r));
                if now != self.agents_at {
                    self.agents_at = now;
                    jobs::agents(&self.link);
                }
                self.after(Tick::Agents, 2000);
            }
            Tick::Agents => {
                (self.agents_at, self.st.agents) = (None, None);
                self.dirty |= topic::APPS | topic::PILL;
            }
            Tick::Update => {
                if self.st.cfg.general.updates {
                    if !self.st.update.busy() {
                        crate::update::look(&self.link);
                    }
                    self.after(Tick::Update, LOOK);
                }
            }
            Tick::Install => self.install_alone(),
            Tick::Clean if self.st.update.busy() => {}
            Tick::Clean => crate::update::clean(),
            Tick::Save => self.save(),
            Tick::Restyle => self.restyle(),
            Tick::Display => self.rebuild(),
            Tick::Wall => {
                if !self.visible || self.unseen {
                    // The card and its driver are worth more to whatever covers the desktop. It is made
                    // again when the desktop shows, and sets in from the still picture that is there then.
                    self.live_wall = None;
                    self.later(Tick::Trim, 0);
                }
            }
            Tick::Trim => {
                if self.shown.panel.is_none() {
                    self.thin_out();
                    // Pictures only panels show come again with them.
                    let mut icons = self.st.icons.borrow_mut();
                    icons.retain(|k, _| !k.starts_with("wall:") && !k.starts_with("preview:"));
                    icons.values().flatten().for_each(|b| b.forget());
                    drop(icons);
                    self.gfx.trim();
                    util::give_back();
                }
            }
            Tick::TrayClick => {
                self.tray_click = None;
                let ours = self.screens.iter().any(|s| s.input == wins::foreground());
                if !ours && !self.soft && self.tray_menu.is_none() && self.panel().is_some_and(|p| matches!(p, What::Quick(_))) {
                    self.close(false);
                }
            }
            Tick::TrayMenu => self.tray_foreground(true),
        }
    }

    // What the system says.

    fn event(&mut self, e: Ev) {
        match e {
            Ev::Active(h, on) => {
                if !self.screens.iter().any(|s| s.input == h) {
                    return;
                }
                // Gone for a moment and back already, which no click does.
                if !on && wins::foreground() == h {
                    return;
                }
                self.active = on;
                if self.tray_menu.is_some() {
                    self.tray_foreground(false);
                    return;
                }
                // The first click on an icon may bring its program forward; the second one still needs the icon.
                if !on && self.tray_click.is_some() {
                    return;
                }
                // Clicking anywhere else closes what is open. If it is on another screen, the keyboard has only gone there.
                let here = |p: &Option<Panel>| p.as_ref().is_some_and(|p| self.screen(p.monitor).is_none_or(|s| s.input == h));
                // What is in the middle of the screen is a window of its own, and stays next to the others.
                if !on && !self.soft && here(&self.shown.panel) && !self.panel().is_some_and(in_the_middle) {
                    self.close(false);
                } else if !on {
                    if here(&self.shown.menu) {
                        self.close_menu();
                    }
                    if matches!(self.panel(), Some(What::Settings(_) | What::Welcome(_))) {
                        // What is typed now goes elsewhere.
                        self.set_field(None);
                    }
                }
            }
            Ev::Shell(code, h) => self.shell(code, h),
            Ev::Clipboard => {
                if self.st.cfg.feeds.clipboard {
                    let _ = self.to.clips.send(());
                }
            }
            Ev::Settings(what) => {
                // SPI_SETDESKWALLPAPER
                if what == 0x14 {
                    self.wallpaper();
                }
                let look = util::system_look();
                if look != self.st.look {
                    self.st.look = look;
                    self.look();
                    self.restyle();
                    self.wallpaper();
                }
                self.after(Tick::Display, 400);
            }
            Ev::Display => self.after(Tick::Display, 400),
            Ev::Light(v) => {
                // The screen that was as bright as this one is the one that changed; the others are asked.
                let was = std::mem::replace(&mut self.st.light, v);
                let held = matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..));
                if let Some(s) = self.st.screens.iter_mut().find(|s| !held && (s.level - was).abs() < 0.02) {
                    s.level = v;
                }
                if !held {
                    let _ = self.to.light.send(power::Cmd::Refresh);
                }
                if let Some(what) = self.bubble.1.changed(Level::Brightness, Instant::now()) {
                    self.instead_of_bubble(what);
                }
            }
            Ev::Resumed => {
                self.after(Tick::Display, 800);
                self.after(Tick::Minute, 0);
                for t in [Tick::Weather, Tick::Calendars, Tick::Github] {
                    self.later(t, 8000);
                }
                let _ = self.to.net.send(net::Cmd::Refresh);
                self.power();
                self.refresh_power();
            }
            Ev::Visible(on) => {
                self.screen_time();
                self.visible = on;
                for s in &mut self.screens {
                    s.set_sparkle_paused(!on);
                }
                self.pace_live_wall();
                self.dirty |= topic::CLOCK;
                if on {
                    self.after(Tick::Display, 1500);
                    // Suspended while off (see Tick::Look): look again now.
                    self.after(Tick::Look, 0);
                }
            }
            Ev::Power => {
                if self.power() {
                    self.refresh_power();
                }
            }
            Ev::Explorer => {
                // A new taskbar knows nothing about the old one, nor about our strips.
                if !self.run.trial {
                    taskbar::cover_again();
                }
                for s in &mut self.screens {
                    s.forget_strip();
                }
                self.reserve();
                self.live_wall = None;
                self.wallpaper();
                self.after(Tick::Cover, 1500);
            }
            Ev::Strip => {
                for s in &mut self.screens {
                    s.check_strip(&self.st);
                }
            }
            Ev::Ending => {
                self.screen_time();
                self.save();
            }
            Ev::Call(Call::Quit) => self.quit(),
            Ev::Call(Call::Show) => self.open(What::Settings(Page::General), None, None),
            Ev::Drop(h, files, text) => self.dropped(h, files, text),
            Ev::Drag(h, at) => self.dragged(h, at),
            Ev::Ask(h, n, a) => self.asked(h, n, a),
            e => self.input(e),
        }
    }

    fn shell(&mut self, code: u32, h: isize) {
        const ACTIVATED: [u32; 2] = [4, 0x8004];
        const FLASH: u32 = 0x8006;
        if code == FLASH && self.pass_to(h) {
            return;
        }
        if code == FLASH {
            if h != self.st.active && self.st.attention.insert(h) {
                self.dirty |= topic::APPS;
                if let Some(id) = self.st.owner.get(&h).cloned() {
                    self.poke(&id, Poke::Hop(LEAP));
                }
            }
            return;
        }
        if ACTIVATED.contains(&code) {
            self.activated();
            for s in &self.screens {
                // A tray app's own popup must be free to appear over Quick settings.
                if !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
        self.after(Tick::Windows, 40);
    }
    /// Something is about to be started: its window is to have the keyboard.
    pub fn expect(&mut self) {
        let known = self.st.wins.iter().filter(|w| !w.minimized).map(|w| w.hwnd).collect();
        let holder = wins::foreground();
        self.passing = Some(Passing { holder, before: self.before, known });
        // Started from the bar, the keyboard is with another program, where somebody may go on typing.
        let ours = self.screens.iter().any(|s| s.input == holder);
        self.later(Tick::Passing, if ours { 15_000 } else { 5000 });
        wins::let_forward();
    }
    /// This is the window that was started, or one that wants to come forward and may not.
    fn pass_to(&mut self, h: isize) -> bool {
        let Some(p) = self.passing.take() else { return false };
        self.cancel(Tick::Passing);
        // Somebody else has the keyboard by now, most likely the right one.
        let still = wins::foreground() == p.holder && h != p.holder;
        if still {
            wins::activate(h);
        }
        still
    }
    /// Let the icon of an app feel something, wherever it can be seen.
    pub fn poke(&mut self, id: &str, p: Poke) {
        let id = &self.st.stand_in(id);
        for s in self.screens.iter_mut().filter(|s| s.side == Side::Here) {
            let _ = s.with(&self.st, self.motion, Slot::Bar(Island::Apps), |cx, s| s.page.poke(cx, id, p));
        }
    }
    /// The icon hops until the app has a new window, or it takes too long.
    pub fn starts(&mut self, id: &str) {
        let had = self.open_windows(id);
        self.starting.retain(|s| s.0 != id);
        // An app that is open already may only come to the front.
        self.starting.push((id.into(), had, if had > 0 { 2 } else { 8 }));
        self.later(Tick::Hop, 0);
    }
    fn open_windows(&self, id: &str) -> usize {
        self.st.tasks.iter().find(|t| t.id == id).map_or(0, |t| t.windows.len())
    }
    fn hop(&mut self) {
        let mut list = std::mem::take(&mut self.starting);
        list.retain_mut(|(id, had, left)| {
            let on = *left > 0 && self.open_windows(id) <= *had;
            if on {
                *left -= 1;
                self.poke(id, Poke::Hop(LEAP));
            }
            on
        });
        self.starting = list;
        let time = self.motion.hop();
        if !self.starting.is_empty() && !time.is_zero() {
            self.after(Tick::Hop, time.as_millis() as u64 + 40);
        }
    }
    /// Another window came to the front.
    fn activated(&mut self) {
        let front = wins::foreground();
        let h = wins::root_owner(front);
        if self.screens.iter().any(|s| s.input == h) || h == 0 {
            return;
        }
        // A window can belong to another one and still have a place of its own in the list.
        let own = self.st.wins.iter().any(|w| w.hwnd == front);
        smooth_core::tasks::used(&mut self.recent, if own { front } else { h });
        if self.st.active != h {
            self.screen_time();
            // Also those that came while it was in front.
            for w in [self.st.active, h] {
                let app = self.st.owner.get(&w).cloned().unwrap_or_default();
                self.read_notes(&app);
            }
            self.st.active = h;
            self.st.attention.remove(&h);
            self.dirty |= topic::APPS;
        }
        self.used.0 = self.st.owner.get(&h).cloned().unwrap_or_default();
    }

    pub fn message(&mut self, m: Msg) {
        let hungry = self.hungry();
        let st = &mut self.st;
        match m {
            Msg::Key(k) => self.key(k),
            Msg::Players(players) => {
                st.players = players;
                st.find_services();
                self.dirty |= topic::PLAYERS | topic::MEDIA;
            }
            Msg::Discord(u) => {
                // It may have been on its way when the preview closed.
                st.discord = u.voice.filter(|v| self.calling.contains(&v.window));
                self.dirty |= topic::DISCORD;
                if u.failed {
                    self.say("Discord", tr("That did not work"));
                } else if let Some((a, on)) = u.now {
                    use os::discord::Action;
                    let what = match (a, on) {
                        (Action::Mute, true) => tr("Microphone muted"),
                        (Action::Mute, false) => tr("Microphone on"),
                        (Action::Deafen, true) => tr("Sound muted"),
                        (Action::Deafen, false) => tr("Sound on"),
                    };
                    self.say("Discord", what);
                }
            }
            Msg::Hushed(name, on) => {
                let what = on.map_or(tr("Plays no sound right now"), |on| if on { tr("Sound muted") } else { tr("Sound on") });
                self.say(&name, what);
            }
            Msg::Track(mut t) => {
                // While it is being dragged, the hand knows better where the song is.
                if let (crate::input::Grab::Slide(Slide::Seek, ..), Some(t), Some(was)) = (&self.grab, &mut t, &st.track) {
                    if t.title == was.title {
                        (t.position, t.at) = (was.position, was.at);
                    }
                }
                let new = t.as_ref().and_then(|t| t.cover.clone());
                match new {
                    Some(p) => {
                        if !st.cover.as_ref().is_some_and(|c| std::sync::Arc::ptr_eq(&c.0, &p)) {
                            let tint = smooth_core::color::accent(&p.rgba());
                            st.cover = Some((p.clone(), Bitmap::new(p.w, p.h, p.bgra.clone()), tint));
                        }
                    }
                    None => st.cover = None,
                }
                if t.as_ref().is_some_and(|t| st.cfg.bar.island_songs && t.playing && !t.title.is_empty() && st.track.as_ref().is_none_or(|was| was.title != t.title)) {
                    st.track_until = Some(Instant::now() + Duration::from_millis(2800));
                }
                st.track = t;
                st.find_services();
                self.dirty |= topic::MEDIA;
            }
            Msg::Levels(v) => {
                let playing = st.track.as_ref().is_some_and(|t| t.playing);
                let Some(v) = active_levels(self.listening.is_some(), playing, v) else { return };
                st.levels = v;
                let flat = v == [0.0; os::audio::BANDS];
                for s in self.screens.iter().filter(|s| flat || s.has_wave()) {
                    s.levels(&v, Duration::from_millis(60));
                }
            }
            Msg::Sound(s) => {
                // While a slider is being dragged it knows better.
                let mine = matches!(&self.grab, crate::input::Grab::Slide(Slide::Volume | Slide::App(_), ..));
                if !mine && st.sound != s {
                    let mic = s.mic.filter(|_| st.sound.mic != s.mic);
                    let turned = st.sound.device == s.device && (st.sound.volume, st.sound.muted) != (s.volume, s.muted);
                    st.sound = s;
                    self.dirty |= topic::SOUND;
                    if let Some(quiet) = mic.filter(|_| std::mem::take(&mut self.tell_mic)) {
                        self.say(tr("Microphone"), if quiet { tr("Microphone muted") } else { tr("Microphone on") });
                    }
                    if let Some(what) = turned.then(|| self.bubble.1.changed(Level::Volume, Instant::now())).flatten() {
                        self.instead_of_bubble(what);
                    }
                }
            }
            Msg::Net(n) => {
                if st.net != n {
                    st.net = n;
                    self.dirty |= topic::NET;
                }
            }
            Msg::Screens(v) => {
                if !matches!(&self.grab, crate::input::Grab::Slide(Slide::Brightness(_), ..)) {
                    st.screens = v;
                    self.dirty |= topic::SOUND;
                }
            }
            Msg::Schemes((mode, plans, rests)) => {
                if (st.mode, &st.plans, st.rests) != (mode, &plans, rests) {
                    (st.mode, st.plans, st.rests) = (mode, plans, rests);
                    self.dirty |= topic::POWER;
                }
            }
            Msg::InUse(v) => {
                st.in_use = v;
                self.dirty |= topic::PRIVACY;
            }
            Msg::Notes(e) => self.notes(e),
            Msg::Tray(e) => self.tray(e),
            Msg::Windows(wins::Change::List) => self.after(Tick::Windows, 40),
            Msg::Windows(wins::Change::Foreground) => {
                self.tray_foreground(false);
                self.after(Tick::Windows, 40);
                if !self.game {
                    for s in &self.screens {
                        if s.side != Side::Gone && !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                            s.raise();
                        }
                    }
                }
            }
            Msg::Behind(n, found) => {
                if n == self.asked {
                    self.behind.extend(found);
                    self.settle_islands();
                }
            }
            Msg::Windows(wins::Change::Moved) => self.after(Tick::Look, 60),
            Msg::Windows(wins::Change::Bubble(h)) => {
                self.bubble.0 = h;
                if let Some(what) = self.bubble.1.window(Instant::now()) {
                    self.instead_of_bubble(what);
                }
            }
            Msg::Windows(wins::Change::Banner) => self.to.notes(notify::Cmd::Look),
            Msg::Windows(wins::Change::Taskbar) => {
                if !self.run.trial {
                    taskbar::cover();
                    self.after(Tick::Cover, 300);
                }
            }
            Msg::Stats(s, top) => {
                // An answer to a question from before another panel or category was chosen.
                let top = top.filter(|t| Some(t.0) == hungry).map(|t| t.1);
                st.cpu.push_back(s.cpu);
                st.traffic.push_back((s.down as f32, s.up as f32));
                while st.cpu.len() > 60 {
                    st.cpu.pop_front();
                }
                st.gpu.push_back(s.gpu.unwrap_or(0.0));
                while st.gpu.len() > 60 {
                    st.gpu.pop_front();
                }
                while st.traffic.len() > 60 {
                    st.traffic.pop_front();
                }
                st.stats = s;
                if let Some(t) = top {
                    st.top = t;
                }
                self.dirty |= topic::STATS;
            }
            Msg::Copied(c) => self.copied(c),
            Msg::Dragged => self.drag_on(),
            Msg::Taken(yes) => self.taken(yes),
            Msg::Icon(k, p) => {
                // Whatever is still in use will be asked for again.
                if st.icons.borrow().len() > 500 {
                    st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
                }
                st.icons.borrow_mut().insert(k, p.map(|p| Bitmap::new(p.w, p.h, p.bgra)));
                self.dirty |= topic::ICONS;
            }
            Msg::Apps(v) => {
                if st.apps == v {
                    return;
                }
                let gone: Vec<String> = st.apps.iter().map(|a| a.id.clone()).filter(|id| !v.iter().any(|a| a.id == *id)).collect();
                if !gone.is_empty() {
                    let mut icons = st.icons.borrow_mut();
                    for id in &gone {
                        icons.remove(id);
                    }
                    self.dirty |= topic::ICONS;
                }
                st.apps = v;
                self.mend_pins();
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH;
            }
            Msg::AppsChanged => {
                self.apps_changed(1200);
            }
            Msg::Uninstalled(_, name, Err(e)) => self.say(&format!("{}: {name}", tr("That did not work")), &e),
            Msg::Uninstalled(id, name, Ok(())) => {
                st.apps.retain(|a| a.id != id);
                st.icons.borrow_mut().remove(&id);
                let start = st.cfg.bar.start_pins.clone().filter(|v| v.contains(&id));
                let bar = Some(st.pins().to_vec()).filter(|v| v.contains(&id));
                if start.is_some() || bar.is_some() {
                    let without = |v: Vec<String>| v.into_iter().filter(|p| *p != id).collect::<Vec<_>>();
                    let (start, bar) = (start.map(without), bar.map(without));
                    self.set(|c| {
                        c.bar.start_pins = start.or(c.bar.start_pins.take());
                        c.bar.pins = bar.or(c.bar.pins.take());
                    });
                }
                self.windows();
                self.refresh_search();
                self.dirty |= topic::APPS | topic::SEARCH | topic::ICONS;
                // Its shortcut may go a moment later, so rescan once it has settled.
                self.apps_changed(2000);
                self.say(&tr("{} is uninstalled").replace("{}", &name), "");
            }
            Msg::Pins(v) => {
                st.taskbar_pins = v.iter().map(|p| p.id.clone()).collect();
                st.shortcuts = v;
                self.mend_pins();
                self.windows();
            }
            Msg::Name(exe, name) => {
                st.names.insert(exe, name);
                self.dirty |= topic::APPS | topic::STATS;
            }
            Msg::Recent(v) => {
                st.recent = v;
                self.dirty |= topic::SEARCH;
            }
            Msg::Files(q, v) => {
                if st.draft(Field::Search).trim() == q {
                    st.results.retain(|h| !matches!(h.icon, IconRef::File(_)));
                    st.results.extend(v.iter().map(crate::search::file_hit));
                    crate::search::sort(&mut st.results);
                    self.dirty |= topic::SEARCH;
                }
            }
            Msg::Weather(w) => match w {
                Some(w) => {
                    st.weather = Some(w);
                    self.dirty |= topic::WEATHER;
                }
                // Perhaps there is no network yet.
                None => self.later(Tick::Weather, 60_000),
            },
            Msg::Towns(v) => {
                st.towns = v;
                self.dirty |= topic::VIEW;
            }
            Msg::Events(v) => {
                st.events = v;
                self.dirty |= topic::AGENDA;
            }
            Msg::Github(v) => {
                st.github = v;
                self.dirty |= topic::GITHUB;
            }
            Msg::Limits(accounts, found) => {
                if st.found.codex_since != found.codex_since {
                    // A new account's lower usage is not a reset of the previous plan.
                    self.used_up.retain(|(id, _, _), _| id != "codex");
                }
                if st.accounts != accounts || st.found != found {
                    (st.accounts, st.found) = (accounts, found);
                    self.dirty |= topic::LIMITS;
                }
                self.limits();
            }
            Msg::Release(a) => self.newest(a),
            Msg::Fetched(v) => {
                if st.update.busy() {
                    st.update.stage = Stage::Fetching(v);
                    self.dirty |= topic::UPDATE;
                }
            }
            Msg::Updated(Ok(())) => {
                st.update.stage = Stage::Ready;
                self.dirty |= topic::UPDATE;
                self.keep_timer();
                self.quit();
            }
            Msg::Updated(Err(e)) => {
                let v = self.st.update.newer().map(|r| r.version);
                // Nobody waits for one that came by itself. It is tried again after the next look.
                let known = std::mem::take(&mut self.unasked) && std::mem::replace(&mut self.stuck, v) == v;
                if self.panel() != Some(&What::Update) && !known {
                    self.say_update(tr("That did not work"), &e);
                }
                self.st.update.stage = Stage::Failed(e);
                self.dirty |= topic::UPDATE;
            }
            Msg::Agents(now) => {
                if now != st.agents {
                    self.agents(now);
                }
            }
            Msg::Wallpaper(small, accent, blurred, whole) => {
                self.whole = whole;
                self.whole_asked.set(false);
                st.wallpaper = Some(Bitmap::new(small.w, small.h, small.bgra));
                self.walls = blurred.into_iter().map(|(id, p)| (id, Bitmap::new(p.w, p.h, p.bgra))).collect();
                let accent = accent.unwrap_or(smooth_core::color::rgb(0x7aa2f7));
                let glass = !self.walls.is_empty();
                if accent != st.accent || glass {
                    st.accent = accent;
                    self.look();
                    self.restyle();
                }
                self.sync_live_wall();
                self.later(Tick::Trim, 3000);
                self.dirty |= topic::WALL;
            }
            Msg::Wallpapers(v) => {
                st.wallpapers = v;
                self.dirty |= topic::WALL;
            }
            Msg::ChosenIcon(id, path) => self.set(move |c| {
                c.bar.icons.insert(id.clone(), path.clone());
            }),
            Msg::Picked(p) => self.picked(p),
        }
    }

    // The desktop around.

    /// Everything about how it looks: language, colours, motion.
    pub fn look(&mut self) {
        let (cfg, sys) = (&self.st.cfg, self.st.look);
        smooth_core::i18n::set_language(smooth_core::i18n::resolve(&cfg.general.language, sys.language));
        smooth_core::i18n::set_typed(&util::typed_languages());
        self.gfx.shared.set_locale(smooth_core::i18n::tag());
        let dark = match cfg.look.theme {
            Theme::Dark => true,
            Theme::Light => false,
            Theme::Auto => sys.dark,
        };
        let explicit_accent = match cfg.look.accent.as_str() {
            "windows" => sys.accent.map(|c| smooth_core::color::readable(smooth_core::color::rgb(c))),
            c => Color::parse(c),
        };
        self.motion = Motion {
            style: if cfg.look.style == MotionStyle::Calm { Style::Calm } else { Style::Springy },
            speed: match cfg.look.speed {
                MotionSpeed::Relaxed => Speed::Relaxed,
                MotionSpeed::Normal => Speed::Normal,
                MotionSpeed::Snappy => Speed::Snappy,
            },
            reduced: match cfg.look.animations {
                Animations::On => false,
                Animations::Off => true,
                Animations::Auto => !sys.animations,
            },
        };
        let strength = smooth_compose::glass::tint(cfg.look.tint, cfg.look.glass == Glass::Liquid);
        self.st.pal = cfg.look.sparkle_look(strength, self.motion.reduced).and_then(|s| s.palette(explicit_accent, strength)).unwrap_or_else(|| {
            let accent = explicit_accent.unwrap_or(self.st.accent);
            Palette::new(dark, accent, strength)
        });
    }
    /// Without transparency in Windows there is nothing to blur.
    fn solid(&self) -> bool {
        // The wallpaper does without: liquid glass was asked for here, so it does not go by Windows.
        self.st.cfg.look.glass == Glass::Solid || !self.st.look.transparency && self.st.cfg.look.glass != Glass::Liquid
    }
    fn wallpaper_glass(&self) -> bool {
        match self.st.cfg.look.glass {
            Glass::Wallpaper => true,
            Glass::Live => !util::win11(),
            Glass::Liquid => !util::win11() || !self.st.look.transparency,
            Glass::Solid => false,
        }
    }
    pub fn restyle(&mut self) {
        let solid = self.solid();
        let use_wall = self.wallpaper_glass();
        for s in &mut self.screens {
            let wall = self.walls.get(&s.m.id).filter(|_| use_wall);
            let _ = s.restyle(&self.st, self.motion, solid, wall);
        }
        self.sync_live_wall();
        self.dirty = topic::ALL;
    }
    fn moving(&self) -> bool {
        self.st.cfg.look.animated_wallpaper && !self.run.hands_off
    }
    fn sync_live_wall(&mut self) {
        if !self.moving() {
            (self.live_wall, self.whole) = (None, None);
            return;
        }
        if self.live_wall.as_ref().is_some_and(|l| !l.stands()) {
            self.live_wall = None;
        }
        // The same picture again must not start the movement anew.
        let new = self.whole.take().filter(|w| !self.live_wall.as_ref().is_some_and(|l| l.is(w)));
        if !self.visible || self.unseen {
            // Another picture is for when somebody sees it.
            if new.is_some() {
                self.live_wall = None;
            }
        } else if let Some(picture) = new {
            self.live_wall = None;
            let front = wins::foreground();
            self.live_wall = crate::live_wall::LiveWall::new(&self.gfx, &picture);
            // Without the desktop of Explorer it does not work out: it is tried again.
            if self.live_wall.is_none() {
                self.whole = Some(picture);
            }
            // A new wallpaper is no reason to take the keyboard from an open panel.
            if self.shown.panel.is_some() && !self.soft && self.screens.iter().any(|s| s.input == front) && wins::foreground() != front {
                win::focus(front);
            }
        }
        if self.live_wall.is_none() && self.whole.is_none() && self.visible && !self.unseen && !self.whole_asked.get() {
            self.wallpaper();
        }
        self.pace_live_wall();
        self.desktop_clock();
    }
    /// It rests while nobody sees it, and goes when that lasts.
    fn pace_live_wall(&mut self) {
        let rests = !self.visible || self.unseen;
        if let Some(l) = &mut self.live_wall {
            l.set_paused(rests);
            if rests {
                self.after(Tick::Wall, 60_000);
            } else {
                self.cancel(Tick::Wall);
            }
        }
    }
    fn desktop_clock(&mut self) {
        let Some(l) = &mut self.live_wall else { return };
        let (x, y, ..) = crate::live_wall::area();
        let day = smooth_core::i18n::long_date(smooth_core::date::Date::of(self.st.now));
        let face = self.screens.first().filter(|_| self.st.cfg.look.desktop_clock).map(|s| crate::live_wall::Face {
            day: smooth_core::i18n::capital(&day),
            time: self.st.clock(smooth_core::date::minutes(self.st.now)),
            at: ((s.m.x - x) as f32 + s.m.w as f32 / 2.0, (s.m.y - y) as f32),
            scale: s.scale,
        });
        l.clock(&self.gfx, face);
    }
    pub fn wallpaper(&self) {
        self.whole_asked.set(self.moving());
        let v = if self.wallpaper_glass() { self.screens.iter().map(|s| (s.m.id, s.m.x, s.m.y, s.m.w, s.m.h)).collect() } else { vec![] };
        let main = self.screens.first().map_or((0, 0), |s| (s.m.x + s.m.w / 2, s.m.y + s.m.h / 2));
        // Liquid glass shows shapes, or nobody would see it bend them.
        jobs::wallpaper(
            &self.link,
            main,
            v,
            if self.st.cfg.look.glass == Glass::Liquid { 4 } else { 9 },
            self.moving().then(|| {
                // A little sharper than the screen, because the movement comes a little closer.
                let (_, _, w, h) = crate::live_wall::area();
                ((w as f32 * 1.1).min(4096.0) as u32, (h as f32 * 1.1 * (4096.0 / (w as f32 * 1.1)).min(1.0)) as u32)
            }),
        );
    }

    fn monitors(&self) -> Vec<util::Monitor> {
        let all = util::monitors();
        match self.run.screens {
            0 if self.st.cfg.bar.all_screens => all,
            0 => all.into_iter().take(1).collect(),
            bits => all.into_iter().enumerate().filter(|(n, _)| bits >> n & 1 == 1).map(|m| m.1).collect(),
        }
    }
    fn build(&mut self) -> Result<()> {
        self.screens.clear();
        for m in self.monitors() {
            self.screens.push(Overlay::new(&self.gfx, &self.st, &m)?);
        }
        for s in &self.screens {
            crate::drop::accept(s.input);
        }
        self.st.monitor = self.screens.first().map_or(0, |s| s.m.id);
        self.st.main = self.st.monitor;
        let px = if self.screens.iter().any(|s| s.scale > 1.55) { 96 } else { 64 };
        if crate::icons::SIZE.swap(px, Relaxed) != px {
            self.st.icons.borrow_mut().retain(|k, _| k.starts_with("tray:"));
        }
        self.restyle();
        // Both take a while to answer, and the panel that shows them should open complete.
        let _ = self.to.light.send(power::Cmd::Refresh);
        let _ = self.to.power.send(power::Pick::Refresh);
        Ok(())
    }
    /// Screens came, went or changed size.
    fn rebuild(&mut self) {
        let same = {
            let now = self.monitors();
            now.len() == self.screens.len() && now.iter().zip(&self.screens).all(|(a, b)| *a == b.m)
        };
        if same {
            if self.gfx.recover() {
                for s in &mut self.screens {
                    s.recover_thumbs();
                }
                self.restyle();
            } else {
                for s in &mut self.screens {
                    s.check_thumbs();
                }
            }
            for s in &mut self.screens {
                s.check_strip(&self.st);
                s.settle();
            }
            return;
        }
        self.start_over();
        // The screens may still be waking up.
        self.after(Tick::Display, 2000);
    }
    pub fn start_over(&mut self) {
        (self.shown, self.hover, self.pointer, self.focus, self.switch_cursor) = (Shown::default(), None, None, None, None);
        self.st.switch_hover = None;
        self.st.islands.clear();
        self.behind.clear();
        self.grab = crate::input::Grab::None;
        self.gfx.recover();
        if self.build().is_ok() {
            if self.failed >= GIVE_BACK {
                self.take_over();
            } else {
                self.reserve();
            }
            self.failed = 0;
        } else {
            self.after(Tick::Display, 2000);
            self.failed += 1;
            if self.failed == GIVE_BACK && !self.run.trial {
                // Nothing to show, so nobody should have to do without the real one.
                keys::stop();
                tray::stop();
                taskbar::give_back(Duration::ZERO);
            }
        }
        self.wallpaper();
        self.look_around();
    }

    /// Something other than our keys has changed the volume or the brightness, and Windows is about to say so.
    fn instead_of_bubble(&mut self, what: Level) {
        // Whoever leaves the volume keys to Windows wants its bubble, and in a game nothing of ours is in the way.
        if keys::VOLUME.load(Relaxed) && !self.game {
            wins::hide_bubble(self.bubble.0);
            self.level_shown(what);
        }
    }
    /// Whether the banners of Windows are in the way: only while the pill really says the same.
    fn banners(&mut self) {
        let (a, b, quiet) = (&self.st.cfg.alerts, &self.st.cfg.bar, self.quiet());
        let told = quiet || a.in_pill && (b.dynamic_island || b.order.contains(&Island::Pill));
        let ours = a.hide_banners && told && self.to.notes.is_some() && self.st.notes_access == notify::Access::Open;
        wins::NO_BANNERS.store(ours && !self.run.trial && !self.game, Relaxed);
        if quiet {
            self.st.waiting.clear();
        }
    }
    /// Whether the pointer is on the pill of the bar.
    fn on_pill(&self) -> bool {
        let (px, py) = self.pointer();
        self.screens.iter().filter(|s| s.side.shows(Island::Pill)).any(|s| {
            let (x, y) = s.point(px - s.m.x, py - s.m.y);
            s.island(Island::Pill).is_some_and(|r| r.contains(x, y))
        })
    }
    /// Whether somebody can see the pill on any screen.
    fn pill_seen(&self) -> bool {
        self.visible && !self.game && self.screens.iter().any(|s| s.side.shows(Island::Pill) && !self.covered.contains(&s.m.id))
    }
    fn take_keys(&self) {
        let g = &self.st.cfg.general;
        let on = !self.run.trial && !self.game;
        let win_only = !self.run.trial && self.game && g.win_key;
        keys::WIN_ONLY.store(win_only, Relaxed);
        keys::WIN.store(on && g.win_key, Relaxed);
        let alt_tab = !self.run.trial && g.alt_tab;
        keys::ALT_TAB.store(alt_tab, Relaxed);
        keys::VOLUME.store(on && g.media_keys, Relaxed);
        // The list of Windows does the job when ours has nothing to show.
        let clips = g.clips_key && self.st.cfg.feeds.clipboard;
        keys::CLIPS.store(on && clips, Relaxed);
        keys::NOTES.store(on && self.st.cfg.home.notifications, Relaxed);
        // Muting matters most in a game.
        let calls = !self.run.trial && g.call_keys;
        keys::CALLS.store(calls, Relaxed);
        if win_only || alt_tab || calls || on && (g.win_key || g.media_keys || clips) {
            keys::start(self.link.post(Msg::Key));
        } else {
            keys::stop();
        }
    }
    /// Hide the taskbar, take the keys: whatever the settings say.
    pub fn take_over(&mut self) {
        self.take_keys();
        let g = &self.st.cfg.general;
        let on = !self.run.trial;
        if on && g.replace_taskbar {
            taskbar::hide();
            self.after(Tick::Cover, 500);
            // Better before there is a tray host of ours in between, but not at any price.
            taskbar::finish(Duration::from_millis(300));
            tray::start(self.link.post(Msg::Tray));
        } else if on {
            tray::stop();
            taskbar::give_back(Duration::ZERO);
            self.st.tray.clear();
        }
        self.reserve();
    }
    /// Keep maximised windows off the bar, or keep an eye on whether they reach it.
    fn reserve(&mut self) {
        let c = &self.st.cfg;
        wins::FOLLOW.store(c.bar.hide == Hide::Covered || (c.bar.dynamic_island && c.bar.adaptive_island), Relaxed);
        let on = c.bar.reserve_space && c.bar.hide == Hide::Never && c.general.replace_taskbar && !self.run.trial;
        for s in &mut self.screens {
            s.reserve(&self.st, on);
        }
    }

    pub fn refresh_apps(&mut self) {
        if self.apps_at.is_none_or(|t| t.elapsed().as_secs() > 600) {
            self.apps_at = Some(Instant::now());
            jobs::apps(&self.link, self.st.cfg.games.exes.clone());
        }
    }
    /// Look at the apps again in `ms`, and twice more: Windows takes some seconds to put a new shortcut into its own
    /// list, or to drop one, and does not say when it has.
    fn apps_changed(&mut self, ms: u64) {
        self.apps_at = None;
        self.apps_again = vec![10_000, 4000];
        self.later(Tick::Apps, ms);
    }
    fn refresh_search(&mut self) {
        if self.panel() != Some(&What::Start) {
            return;
        }
        let q = self.st.draft(Field::Search).to_string();
        if q.trim().is_empty() {
            return;
        }
        self.st.results = crate::search::refresh(&self.st, &q, &self.st.results);
        self.st.selected = self.st.selected.min(self.st.results.len().saturating_sub(1));
    }

    /// Exchange pins that cannot be started for the apps they stand for.
    fn mend_pins(&mut self) {
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mend = |v: &[String]| smooth_core::tasks::mend(v, &st.shortcuts, &apps);
        let (bar, start) = (st.cfg.bar.pins.as_deref().map(mend), st.cfg.bar.start_pins.as_deref().map(mend));
        st.taskbar_pins = mend(&st.taskbar_pins);
        self.set(|c| (c.bar.pins, c.bar.start_pins) = (bar, start));
    }

    /// Read the list of windows and match them with apps.
    /// The frames of other programs' windows, as the settings want them.
    fn dress(&mut self) {
        let (st, f) = (&self.st, &self.st.cfg.frames);
        if self.run.trial || self.run.hands_off || !f.on() && self.frames.is_empty() {
            return;
        }
        use windows::Win32::Graphics::Dwm::*;
        let look = frames::Dress {
            material: match f.material {
                Material::Own => None,
                Material::Mica => Some(DWMSBT_MAINWINDOW.0),
                Material::Alt => Some(DWMSBT_TABBEDWINDOW.0),
                Material::Acrylic => Some(DWMSBT_TRANSIENTWINDOW.0),
            },
            corners: match f.corners {
                Corners::Own => None,
                Corners::Square => Some(DWMWCP_DONOTROUND.0),
                Corners::Small => Some(DWMWCP_ROUNDSMALL.0),
                Corners::Round => Some(DWMWCP_ROUND.0),
            },
            dark: f.dark && frames::dark_programs(),
        };
        let left_alone = |w: &wins::Win| {
            let exe = w.exe.to_lowercase();
            exe.contains("\\steamapps\\common\\") || st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || st.owner.get(&w.hwnd).is_some_and(|id| f.except.contains(id))
        };
        self.frames.dress(st.wins.iter().map(|w| (w.hwnd, if left_alone(w) { Default::default() } else { look })));
    }
    pub fn windows(&mut self) {
        let list = self.lister.list();
        let st = &mut self.st;
        let apps: Vec<(&str, &str)> = st.apps.iter().map(|a| (a.id.as_str(), a.target.as_str())).collect();
        let mut owner = HashMap::new();
        for w in &list {
            let own = smooth_core::tasks::own_shortcut(&w.aumid, &st.shortcuts, &apps).map(str::to_string);
            let app = || smooth_core::tasks::match_app(&w.aumid, &w.exe, &apps).map(|i| st.apps[i].id.clone());
            let id = own.or_else(app).unwrap_or_else(|| {
                // A pinned program that is not in the app list goes by its path.
                if !w.exe.is_empty() {
                    w.exe.clone()
                } else {
                    w.aumid.clone()
                }
            });
            owner.insert(w.hwnd, id);
        }
        let pairs: Vec<(isize, String)> = list.iter().map(|w| (w.hwnd, owner[&w.hwnd].clone())).collect();
        let pins = st.pins().to_vec();
        if st.cfg.bar.pins.is_none() && self.pins_were != pins {
            // The taskbar's pins arrive after the first look at the windows, and again with better ids. An arrangement
            // of one's own is in the settings.
            smooth_core::tasks::pins_first(&mut st.order, &pins);
            self.pins_were.clone_from(&pins);
        }
        let mut tasks = smooth_core::tasks::arrange(&mut st.order, &pins, &pairs, &st.cfg.bar.hidden_apps);
        st.sort_groups(&mut tasks);
        for id in owner.values() {
            if id.contains(":\\") && !st.apps.iter().any(|a| a.id == *id) && !st.names.contains_key(id) {
                st.names.insert(id.clone(), util::file_stem(id));
                jobs::describe(&self.link, id.clone());
            }
        }
        for t in smooth_core::tasks::opened(&st.tasks, &tasks).filter(|t| t.id.contains(":\\") && st.icons.borrow().contains_key(&t.id)) {
            // Its picture was looked for while there was no window to ask.
            self.to.loader.load(t.id.clone(), t.windows.first().copied());
        }
        if tasks != st.tasks || list != st.wins {
            self.dirty |= topic::APPS;
        }
        st.attention.retain(|h| owner.contains_key(h));
        (st.wins, st.owner, st.tasks) = (list, owner, tasks);
        if st.find_services() {
            self.dirty |= topic::MEDIA;
        }
        self.dress();
        if let Some(id) = self.panel().and_then(|w| match w {
            What::Windows(id) => Some(id.clone()),
            _ => None,
        }) {
            if !self.st.owner.values().any(|o| o == &id) {
                self.close(false);
                if self.revealed.is_some() {
                    self.after(Tick::Look, 60);
                }
            }
        }
        self.recent.retain(|h| wins::exists(*h));
        self.activated();
        // A group can dissolve while it is open.
        if matches!(self.panel(), Some(What::Group(id)) if !self.st.folders.iter().any(|g| g.id == *id)) {
            self.close(true);
        }
        // The last window of the app that is being looked at is gone, so there is nothing to look at.
        if matches!(self.panel(), Some(What::Windows(id)) if !self.st.owner.values().any(|o| o == id)) {
            self.close(!self.soft);
        }
        if let Some(p) = &self.passing {
            if let Some(h) = self.st.wins.iter().find(|w| !w.minimized && !p.known.contains(&w.hwnd)).map(|w| w.hwnd) {
                self.pass_to(h);
            }
        }
    }

    /// Step aside on screens where something covers everything; respect the Start and switcher preferences in games.
    pub fn look_around(&mut self) {
        let foreground = wins::foreground();
        // Start takes focus from the game. Keep checking the window it will return to.
        let front = if self.game && self.panel().is_some() && self.before != 0 && self.screens.iter().any(|s| s.input == foreground) { self.before } else { foreground };
        let mut covered: Vec<isize> = vec![];
        self.reached.clear();
        for s in &self.screens {
            let reaches = |w: &wins::Win| !w.minimized && wins::reaches(w.hwnd, s.m.id, s.area(&self.st));
            if self.st.cfg.bar.hide == Hide::Covered && self.st.wins.iter().any(reaches) {
                self.reached.push(s.m.id);
            }
            // What is in front on that screen decides, not only what has the keyboard.
            let top = self.st.wins.iter().find(|w| w.monitor == s.m.id && !w.minimized).map(|w| w.hwnd);
            if [Some(front), top].into_iter().flatten().any(|h| wins::fullscreen(h) == Some(s.m.id)) {
                covered.push(s.m.id);
            }
        }
        let front_is_game = !covered.is_empty() && {
            let exe = self.st.wins.iter().find(|w| w.hwnd == front).map(|w| w.exe.to_lowercase()).unwrap_or_default();
            let known = exe.contains("\\steamapps\\common\\") || self.st.cfg.games.exes.iter().any(|e| exe.ends_with(&e.to_lowercase())) || wins::listed_game(&exe);
            wins::fullscreen(front).is_some() && known || wins::game_running()
        };
        let front_is_shell_overlay = self.game && !front_is_game && wins::shell_overlay(front);
        let game = step_aside_game(self.st.cfg.games.step_aside, self.game, !covered.is_empty(), front_is_game, front_is_shell_overlay);
        if game != self.game {
            self.game = game;
            if game {
                self.close(false);
                self.take_keys();
            } else {
                self.take_over();
            }
            for s in &self.screens {
                s.vanish(game);
            }
            self.dirty |= topic::CLOCK;
        }
        // After the game was looked for: a player is none.
        self.watch_player();
        if let Some((m, ..)) = self.watching {
            if !covered.contains(&m) {
                covered.push(m);
            }
        }
        if let Some(m) = self.revealed {
            // Shown by the pointer at the edge; hidden again once the pointer is elsewhere.
            let (near, over_soft) = if !covered.contains(&m) {
                self.screens
                    .iter()
                    .find(|s| s.m.id == m)
                    .map(|s| {
                        let (in_soft, keeps_bar) = self.over_soft(s);
                        (self.near(s) || keeps_bar, in_soft)
                    })
                    .unwrap_or((false, false))
            } else {
                (false, false)
            };
            let busy = (self.shown.panel.is_some() && !self.soft) || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None) || self.in_tray_menu();
            if !near && !busy {
                self.revealed = None;
                if self.soft && !over_soft {
                    self.close(false);
                }
            } else {
                self.after(Tick::Look, 150);
            }
        }
        if !self.run.trial && self.st.cfg.general.persistence && !self.game && !taskbar::hidden() {
            taskbar::hide();
            taskbar::cover();
            for s in &self.screens {
                if !covered.contains(&s.m.id) {
                    s.raise();
                }
            }
        }
        self.covered = covered;
        // The settings stay open next to other windows, but not on top of a video.
        if self.shown.panel.as_ref().is_some_and(|p| matches!(p.what, What::Settings(_)) && wins::fullscreen(front) == Some(p.monitor)) {
            self.close(false);
        }
        // Nobody sees the desktop when every screen has a window all over it.
        self.unseen =
            !self.screens.is_empty() && self.screens.iter().all(|s| self.covered.contains(&s.m.id) || self.st.wins.iter().any(|w| !w.minimized && w.monitor == s.m.id && wins::zoomed(w.hwnd)));
        self.adapt_islands();
        // One that did not work out still has its picture, and is not tried at every look.
        if self.live_wall.is_none() && self.whole.is_none() && !self.unseen && self.visible && self.moving() {
            self.sync_live_wall();
        } else {
            self.pace_live_wall();
        }
        self.aside();
        if !self.game && (self.revealed.is_some() || self.shown.panel.is_some() || self.shown.menu.is_some()) {
            self.after(Tick::Look, 350);
            for s in &self.screens {
                if s.side != Side::Gone && !self.tray_menu.as_ref().is_some_and(|menu| menu.input == s.input) {
                    s.raise();
                }
            }
        }
    }
    /// Spotify and others show a video all over their maximised window once the pointer rests, without
    /// telling Windows that it is full screen. Says whether that began or ended.
    fn watch_player(&mut self) -> bool {
        let was = self.watching.map(|w| w.0);
        let front = wins::foreground();
        let pointer = self.pointer();
        let used = self.shown.panel.is_some() || self.shown.menu.is_some() || !matches!(self.grab, crate::input::Grab::None);
        let place = if self.game || self.run.hands_off || used { None } else { self.player_all_over(front) };
        self.watching = place.and_then(|m| match self.watching {
            Some((on, h, at)) if (on, h) == (m, front) => still(at, pointer).then_some((on, h, at)),
            _ => {
                let near = self.screens.iter().any(|s| s.m.id == m && self.near(s));
                (!near && util::idle_ms() >= RESTS).then_some((m, front, pointer))
            }
        });
        if self.watching.is_some() {
            self.later(Tick::Watch, 90);
        } else if place.is_some() {
            self.later(Tick::Watch, (RESTS.saturating_sub(util::idle_ms()) as u64).max(250));
        } else {
            self.cancel(Tick::Watch);
        }
        self.watching.map(|w| w.0) != was
    }
    /// The screen that the window in front fills, if it belongs to the player of what is playing.
    /// Browsers are left out: their videos do go full screen.
    fn player_all_over(&self, front: isize) -> Option<isize> {
        let t = self.st.track.as_ref().filter(|t| t.playing && !t.app.is_empty())?;
        let w = self.st.wins.iter().find(|w| w.hwnd == front && !w.minimized)?;
        let owner = self.st.owner.get(&w.hwnd)?;
        smooth_core::tasks::media_owner(&t.app, std::iter::once((owner.as_str(), w.aumid.as_str(), w.exe.as_str())))?;
        if wins::classify_top_app(&w.exe, "") == wins::TopKind::TopChrome {
            return None;
        }
        wins::fills(front)
    }
    fn adapt_islands(&mut self) {
        if self.game || !self.st.adaptive_island() {
            if !self.st.islands.is_empty() {
                self.st.islands.clear();
                self.behind.clear();
                self.dirty |= topic::PILL;
            }
            return;
        }
        self.asked += 1;
        let mut ask: crate::jobs::Peeks = vec![];
        for s in &self.screens {
            let id = s.m.id;
            // Keep the context and the last answer: without them the island came back inflated.
            if self.covered.contains(&id) {
                continue;
            }
            let zone = Self::behind_zone(s);
            let there: Vec<isize> = self.st.wins.iter().filter(|w| !w.minimized && wins::occupies(w.hwnd, id, zone)).map(|w| w.hwnd).collect();
            if there.is_empty() {
                self.behind.insert(id, Some(Default::default()));
            } else {
                ask.push((id, zone, there));
            }
        }
        if !ask.is_empty() {
            let _ = self.to.behind.send((self.asked, ask));
        }
        self.settle_islands();
    }
    /// The part of a screen the island may lie over, on the desktop.
    fn behind_zone(s: &Overlay) -> behind::Zone {
        let cx = s.m.x + s.m.w / 2;
        let half = (220.0 * s.scale).round() as i32;
        (cx - half, s.m.y, cx + half, s.m.y + (52.0 * s.scale).round() as i32)
    }
    /// Give each island the largest shape that covers nothing worth reading.
    fn settle_islands(&mut self) {
        if self.game || !self.st.adaptive_island() {
            return;
        }
        let now = Instant::now();
        let mut recheck = None;
        for s in &self.screens {
            let id = s.m.id;
            if self.covered.contains(&id) {
                continue;
            }
            // Until the first answer it stays as it is.
            let Some(room) = self.behind.get(&id) else { continue };
            let current = self.st.islands.get(&id).map(|i| i.mode);
            let next = match room {
                Some(strip) => {
                    let fits = |mode: IslandMode| {
                        // At its narrowest: what is left of the room it fills afterwards.
                        let (w, h) = s.pill_room(&self.st, mode, Some(0.0));
                        // It takes more room to grow than to stay, or it would flicker at the limit.
                        let air = if current.is_some_and(|c| c <= mode) { 4.0 } else { 10.0 } * s.scale;
                        strip.fits(w + air * 2.0, h + 2.0 * s.scale)
                    };
                    [IslandMode::Rest, IslandMode::Compact].into_iter().find(|m| fits(*m)).unwrap_or(IslandMode::Tucked)
                }
                // Go by what the program is.
                None => {
                    let zone = Self::behind_zone(s);
                    match self.st.wins.iter().filter(|w| !w.minimized).map(|w| wins::top_kind(w.hwnd, id, zone, &w.exe)).find(|k| *k != wins::TopKind::Clear) {
                        Some(wins::TopKind::TopChrome) => IslandMode::Tucked,
                        Some(wins::TopKind::Titlebar) => IslandMode::Compact,
                        _ => IslandMode::Rest,
                    }
                }
            };
            let (wide, tone) = room.as_ref().map_or((None, None), |strip| {
                let h = s.pill_room(&self.st, next, Some(0.0)).1 + 2.0 * s.scale;
                (strip.room(h).map(|w| w / s.scale - 16.0), strip.color.filter(|_| self.st.cfg.bar.island_tone).and_then(island_tone))
            });
            let context = self.st.islands.entry(id).or_default();
            let before = context.mode;
            // Small differences are not worth a movement.
            if context.room.is_some() != wide.is_some() || context.room.zip(wide).is_some_and(|(a, b)| (a - b).abs() >= 8.0) {
                context.room = wide;
                self.dirty |= topic::PILL;
            }
            let far = |a: Color, b: Color| (a.r - b.r).abs().max((a.g - b.g).abs()).max((a.b - b.b).abs()) > 0.02;
            if context.tone.is_some() != tone.is_some() || context.tone.zip(tone).is_some_and(|(a, b)| far(a, b)) {
                context.tone = tone;
                self.dirty |= topic::PILL;
            }
            if let Some(t) = context.adapt(next, now) {
                recheck = Some(recheck.map_or(t, |old: Instant| old.min(t)));
            }
            if context.mode != before {
                self.dirty |= topic::PILL;
            }
        }
        if let Some(t) = recheck {
            self.at(Tick::Look, t);
        }
    }

    fn watch_edges(&self) -> bool {
        // The island is watched even where it sits in the bar, to know what the pointer rests on.
        self.visible && !self.game && self.screens.iter().any(|s| !self.covered.contains(&s.m.id) && (s.side != Side::Here || self.st.cfg.bar.dynamic_island))
    }

    /// Share the hidden bar's pointer sampling. A tucked pill has no input window
    /// region: Windows sends tab clicks and drag gestures straight to the app.
    fn peek_islands(&mut self, pressed: bool) {
        let now = Instant::now();
        let (px, py) = self.pointer();
        let sliding = matches!(self.grab, crate::input::Grab::Slide(..));
        let free = !pressed && matches!(self.grab, crate::input::Grab::None) && self.shown.panel.is_none() && self.shown.menu.is_none();
        // A press or slide that began on the island keeps it, wherever the pointer goes.
        let held = if pressed || sliding { self.st.pointed } else { None };
        let (mut pointed, mut moved) = (None, false);
        for s in &self.screens {
            let id = s.m.id;
            let shows = self.st.cfg.bar.dynamic_island && s.side.shows(Island::Pill) && !self.covered.contains(&id) && !self.game;
            let rect = s.island(Island::Pill).filter(|_| shows);
            let (x, y) = s.point(px - s.m.x, py - s.m.y);
            // The strip between the island and the edge of the screen counts too; a tucked one that is shut does not.
            let over = rect.is_some_and(|r| x >= r.x && x < r.right() && y < r.bottom() && y >= if r.y < 20.0 { 0.0 } else { r.y });
            let shut = self.st.island_visual(id) == IslandMode::Tucked && !self.st.islands.get(&id).is_some_and(|c| c.peek);
            if (held == Some(id) && shows || free && over && !shut) && pointed.is_none() {
                pointed = Some(id);
            }
            let Some(context) = self.st.islands.get(&id) else { continue };
            if context.mode == IslandMode::Full || pressed && context.peek {
                // Keep controls under the cursor during a press.
                continue;
            }
            let at = if free { rect.filter(|r| context.contains(*r, x, y)).map(|_| (x, y)) } else { None };
            if self.st.islands.get_mut(&id).is_some_and(|i| i.point(at, now)) {
                self.dirty |= topic::PILL;
                moved = true;
            }
        }
        if pointed != self.st.pointed {
            match pointed {
                Some(_) => {
                    if self.st.pointed.is_none() {
                        self.st.pointed_since = Some(now);
                    }
                    self.st.pointed_left = None;
                }
                None => {
                    self.st.pointed_since = None;
                    self.st.pointed_left = Some(now);
                }
            }
            self.st.pointed = pointed;
            self.dirty |= topic::PILL;
            moved = true;
        }
        self.st.note_pill(now);
        if moved {
            // A mode that waited for the pointer to go takes effect now.
            self.settle_islands();
        }
    }

    /// Show as much of the bar on each screen as is wanted there.
    pub fn aside(&mut self) {
        for n in 0..self.screens.len() {
            let id = self.screens[n].m.id;
            let full = self.covered.contains(&id) || self.game && self.covered.is_empty();
            self.screens[n].keep_off(&self.st, full);
            let s = &self.screens[n];
            let away = full || self.st.cfg.bar.hide == Hide::Always || self.reached.contains(&id);
            // It does not leave from under the pointer, except for something that is full screen.
            if away && !full && s.side == Side::Here && self.revealed.is_none() && self.near(s) {
                self.revealed = Some(id);
                self.after(Tick::Look, 400);
            }
            let s = &self.screens[n];
            let panel = self.shown.panel.as_ref().filter(|p| p.monitor == id).map(|p| in_the_middle(&p.what));
            let cargo = self.shown.cargo.as_ref().is_some_and(|c| s.concerns(c)) || self.taking.as_ref().is_some_and(|t| s.touches(t.size, t.at));
            let menu = self.shown.menu.as_ref().is_some_and(|p| p.monitor == id);
            // A screenshot preview can float above the pill while the other islands stay hidden.
            let shot = panel.is_some() && self.panel() == Some(&What::Shot);
            // Nor does the pill, while it is pointed at.
            let pointed = s.side == Side::Pill && matches!(self.hover, Some((w, Slot::Bar(Island::Pill), _)) if w == s.input);
            let side = Side::of(Scene {
                away,
                revealed: self.revealed == Some(id),
                used: panel == Some(false) && !shot || panel.is_none() && menu,
                middle: panel == Some(true) || cargo || self.shown.picker.as_ref().is_some_and(|p| p.monitor == id),
                news: pointed || shot || self.news(full) || (self.st.cfg.bar.dynamic_island && !full),
            });
            if s.side != side {
                let from = self.along(&self.screens[n]);
                self.screens[n].step_aside(&self.st, self.motion, side, from);
                self.dirty |= topic::CLOCK;
            }
            if pointed {
                self.after(Tick::Look, 400);
            }
        }
        if self.watch_edges() {
            self.after(Tick::Edge, 90);
        } else {
            self.cancel(Tick::Edge);
            self.edge_since = None;
            self.release_pointed();
        }
    }
    /// Nobody samples the pointer now, so nothing may stay held on the island.
    fn release_pointed(&mut self) {
        self.st.pill_seen = None;
        for i in self.st.islands.values_mut().filter(|i| i.peek) {
            i.close();
            self.dirty |= topic::PILL;
        }
        if self.st.pointed.take().is_some() {
            self.st.pointed_since = None;
            self.st.pointed_left = Some(Instant::now());
            self.dirty |= topic::PILL;
        }
    }
    /// Has the pill something to say that is worth coming out for? Over a video only the volume and the brightness are.
    fn news(&self, full: bool) -> bool {
        let (st, now) = (&self.st, Instant::now());
        let secs = Duration::from_secs(st.cfg.alerts.seconds as u64);
        // A code is offered for longer than anyone wants the pill in the way.
        let code = st.code.as_ref().is_some_and(|c| c.until > now && (c.copied || c.until - now + secs > CODE));
        let shot = st.shot.is_some_and(|s| s.until > now);
        st.level.is_some_and(|l| l.1 > now) || !full && (shot || st.toast.as_ref().is_some_and(|t| t.until > now) || code)
    }
    /// Where the pointer is on the desktop. Automatic checks only pretend to have one.
    pub fn pointer(&self) -> (i32, i32) {
        if self.run.hands_off {
            self.last
        } else {
            util::cursor()
        }
    }
    /// How far the pointer is from the edge the bar is at, if it is on that screen.
    pub fn depth(&self, s: &Overlay) -> Option<i32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then_some(if self.st.cfg.bar.edge == Edge::Bottom { s.m.y + s.m.h - y } else { y - s.m.y })
    }
    /// Where along the bar the pointer is, if it is on that screen.
    fn along(&self, s: &Overlay) -> Option<f32> {
        let (x, y) = self.pointer();
        (util::monitor_at(x, y) == s.m.id).then(|| s.point(x - s.m.x, 0).0)
    }
    pub fn at_edge(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) <= (6.0 * s.scale).max(4.0))
    }
    fn near(&self, s: &Overlay) -> bool {
        self.depth(s).is_some_and(|d| (d as f32) < 68.0 * s.scale)
    }
    /// Returns `(in_soft, keeps_bar)` for the soft panel on screen `s`, if any.
    fn over_soft(&self, s: &Overlay) -> (bool, bool) {
        if !self.soft {
            return (false, false);
        }
        let Some(p) = self.shown.panel.as_ref().filter(|p| p.monitor == s.m.id) else {
            return (false, false);
        };
        let Some((zone, same_edge)) = s.soft_zone(&self.st, p) else {
            return (false, false);
        };
        let (x, y) = self.pointer();
        let inside = zone.contains(x as f32, y as f32);
        (inside, inside && same_edge)
    }

    fn power(&mut self) -> bool {
        let before = self.st.battery;
        let b = power::battery();
        if b != before {
            self.st.battery = b;
            self.dirty |= topic::POWER;
        }
        power_source_changed(before, b)
    }
    fn refresh_power(&mut self) {
        let _ = self.to.power.send(power::Pick::Refresh);
        let _ = self.to.light.send(power::Cmd::Refresh);
    }
    /// Give the time since the last look to the app that was in front, unless nobody was there.
    fn screen_time(&mut self) {
        let now = util::now();
        let secs = now - self.used.1;
        self.used.1 = now;
        if self.visible && (1..=300).contains(&secs) && util::idle_seconds() < 180 && !self.used.0.is_empty() {
            let id = self.used.0.clone();
            self.st.screen.add(self.st.today(), &id, secs);
            self.unsaved.screen = true;
            self.after(Tick::Save, 60_000);
            self.dirty |= topic::SCREEN;
        }
    }

    // Panels.

    pub fn panel(&self) -> Option<&What> {
        self.shown.panel.as_ref().map(|p| &p.what)
    }
    /// The screen to open something on when nobody said which.
    pub fn here(&self) -> isize {
        let (x, y) = util::cursor();
        let m = util::monitor_at(x, y);
        if self.screens.iter().any(|s| s.m.id == m) {
            m
        } else {
            self.st.monitor
        }
    }
    pub fn screen(&self, id: isize) -> Option<&Overlay> {
        self.screens.iter().find(|s| s.m.id == id)
    }

    /// Open a panel. `from`: what it belongs to; found out when not given.
    pub fn open(&mut self, what: What, monitor: Option<isize>, from: Option<Rect>) {
        self.clear_tray_menu();
        self.close_menu();
        self.cancel(Tick::Unhover);
        // A screen that has just lost its bar cannot show anything.
        let monitor = monitor.filter(|m| self.screen(*m).is_some()).unwrap_or_else(|| match &self.shown.panel {
            Some(p) => p.monitor,
            None => self.here(),
        });
        let island = match &what {
            What::Widget(i) => *i,
            What::Weather | What::Quick(_) => Island::Status,
            What::Start if self.st.cfg.bar.floating_panels => Island::Apps,
            What::Windows(_) | What::Group(_) => Island::Apps,
            _ => Island::Pill,
        };
        let from = from.or_else(|| {
            let s = self.screen(monitor)?;
            let group = matches!(what, What::Group(_));
            if !group && (!self.st.cfg.bar.floating_panels || crate::overlay::panel_owner(&what).is_none()) {
                return s.island(island).or_else(|| s.island(Island::Pill));
            }
            // Keyboard shortcuts and deeper Quick settings pages use the same button as a click.
            let target = if matches!(what, What::Quick(_)) { &What::Quick(Quick::Main) } else { &what };
            let bar = s.surface(Slot::Bar(island)).or_else(|| s.surface(Slot::Bar(Island::Pill)))?;
            // A group that has no room on the bar is behind the button for the rest.
            let button = bar.page.out.spots.iter().find(|b| matches!(&b.act, Act::Toggle(w) if w == target || group && *w == What::Widget(Island::Apps)));
            Some(button.map_or(bar.rect, |b| b.r.offset(bar.rect.x, bar.rect.y)))
        });
        if self.game && matches!(what, What::Start | What::Switcher) {
            if let Some(screen) = self.screen(monitor) {
                screen.vanish(false);
            }
        }
        let fresh = self.panel() != Some(&what);
        let was = std::mem::take(&mut self.soft);
        self.shown.panel = Some(Panel { what: what.clone(), monitor, from: from.unwrap_or(rect(0.0, 0.0, 0.0, 0.0)) });
        self.passing = None;
        self.shown.tip = None;
        self.st.monitor = monitor;
        self.focus = None;
        self.set_field(None);
        if fresh {
            self.switch_cursor = matches!(what, What::Switcher).then(|| self.pointer());
            self.st.switch_hover = None;
        }
        if fresh || was {
            self.prepare(&what);
        }
        self.dirty |= topic::VIEW;
        // A game can keep recentering the pointer until it loses foreground focus.
        let switcher = what == What::Switcher;
        if !switcher && !self.run.hands_off {
            self.aside();
            if let Some(s) = self.screen(monitor) {
                s.raise();
            }
        }
        if !self.run.hands_off && (!switcher || self.game || wins::fullscreen(wins::foreground()).is_some() || win::cursor_confined()) {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
                if switcher && wins::foreground() == h {
                    win::release_cursor();
                    self.switch_cursor = Some(self.pointer());
                }
            }
        }
    }
    /// Open by pointing: no keyboard, and it leaves with the pointer.
    pub fn open_soft(&mut self, what: What, monitor: isize, from: Rect) {
        self.shown.panel = Some(Panel { what, monitor, from });
        self.shown.tip = None;
        self.soft = true;
        self.dirty |= topic::VIEW;
    }
    fn widget(&self) -> Option<Island> {
        match self.shown.panel.as_ref().map(|p| &p.what) {
            Some(What::Widget(i)) => Some(*i),
            _ => None,
        }
    }
    /// What the open panel lists programs by.
    fn hungry(&self) -> Option<os::stats::By> {
        use os::stats::By;
        match self.widget()? {
            Island::Memory => Some(By::Memory),
            Island::Cpu => Some(By::Cpu),
            Island::Gpu => Some(By::Gpu(self.st.gpu_part)),
            _ => None,
        }
    }
    /// Have ready what a panel is going to show.
    fn prepare(&mut self, w: &What) {
        self.st.mixer = false;
        match w {
            What::Start => {
                self.st.category = None;
                self.st.drafts.insert(Field::Search, TextBox::default());
                (self.st.results, self.st.selected) = (vec![], 0);
                self.set_field(Some(Field::Search));
                self.refresh_apps();
                if self.st.cfg.search.recent {
                    jobs::recent(&self.link);
                }
            }
            What::Clips => self.open_clips(),
            What::Group(id) => {
                self.st.renaming = Some(*id);
                self.name_draft();
            }
            What::Home => {
                self.st.day = self.st.today();
                self.st.now = util::local_now();
            }
            What::Quick(q) => {
                self.st.night_light = os::night_light::active();
                let _ = self.to.power.send(power::Pick::Refresh);
                let _ = self.to.light.send(power::Cmd::Refresh);
                match q {
                    Quick::Wifi | Quick::Bluetooth => {
                        self.forget_password();
                        self.after(Tick::Rescan, 0);
                    }
                    Quick::Main => {
                        let _ = self.to.net.send(net::Cmd::Refresh);
                    }
                    _ => {}
                }
            }
            What::Update if self.st.update.release.is_none() => self.look_for_update(),
            What::Widget(Island::Wallpaper) => jobs::wallpapers(&self.link),
            What::Widget(Island::Ai) => self.after(Tick::Limits, 0),
            What::Widget(Island::ScreenTime) => {
                self.st.screen_day = 0;
                self.screen_time();
            }
            What::Widget(Island::Memory | Island::Cpu | Island::Gpu | Island::Disk | Island::Network) => {
                self.st.top.clear();
                self.st.gpu_part = Default::default();
                self.later(Tick::Stats, 0);
            }
            What::Settings(_) => {
                let c = &self.st.cfg;
                for (f, t) in [(Field::Name, &c.general.name), (Field::Font, &c.look.font), (Field::Github, &c.feeds.github)] {
                    self.st.drafts.insert(f, TextBox::new(t));
                }
                self.st.autostart = crate::install::autostart();
                self.st.claude_ready = crate::install::claude_ready();
            }
            _ => {}
        }
    }
    /// Close what is open. `back`: return the keyboard to whoever had it.
    pub fn close(&mut self, back: bool) {
        self.month_wheel = Default::default();
        self.clear_tray_menu();
        self.close_menu();
        self.shown.tip = None;
        let Some(p) = self.shown.panel.take() else { return };
        if p.what == What::Switcher {
            self.clear_switch();
        }
        self.commit_field();
        self.set_field(None);
        self.forget_password();
        if matches!(p.what, What::Welcome(_)) && !self.st.cfg.general.welcomed {
            self.set(|c| c.general.welcomed = true);
        }
        self.focus = None;
        self.soft = false;
        self.switch_cursor = None;
        self.dirty |= topic::VIEW;
        self.later(Tick::Trim, 5000);
        if back {
            self.hand_back();
        }
        self.before = 0;
        if self.game {
            if let Some(screen) = self.screen(p.monitor) {
                screen.vanish(true);
            }
        }
    }
    /// Return the keyboard to whoever had it, if it is still with us.
    fn hand_back(&mut self) {
        let mine = wins::foreground();
        if self.before != 0 && self.screens.iter().any(|s| s.input == mine) {
            // The window that was in front may be the one that was just closed.
            let next = Some(self.before).filter(|w| wins::exists(*w)).or_else(|| self.st.wins.iter().find(|w| !w.minimized && wins::exists(w.hwnd)).map(|w| w.hwnd));
            if let Some(w) = next {
                wins::activate(w);
            }
        }
        self.before = 0;
    }
    pub fn forget_password(&mut self) {
        self.st.wifi_ask = None;
        self.st.drafts.remove(&Field::WifiPassword);
    }
    pub fn close_menu(&mut self) {
        if self.shown.menu.take().is_some() {
            self.focus = None;
            self.dirty |= topic::VIEW;
        }
    }
    /// Close the menu when nothing comes after it that would have the keyboard.
    pub fn leave_menu(&mut self) {
        self.close_menu();
        // An open panel goes on using it. One that opened by itself never had it.
        if self.shown.panel.is_none() || self.soft {
            self.hand_back();
        }
    }
    pub fn open_menu(&mut self, what: What, monitor: isize, x: f32, y: f32) {
        self.clear_tray_menu();
        self.shown.tip = None;
        self.cancel(Tick::Tip);
        self.focus = None;
        self.shown.menu = Some(Panel { what, monitor, from: rect(x, y, 0.0, 0.0) });
        self.dirty |= topic::VIEW;
        if !self.run.hands_off {
            if let Some(h) = self.screen(monitor).map(|s| s.input) {
                let front = wins::foreground();
                if front != h {
                    if !self.screens.iter().any(|s| s.input == front) {
                        self.before = front;
                    }
                    win::focus(h);
                }
            }
        }
    }
    /// Whether this is already open, in any of its variants.
    pub fn is_open(&self, w: &What, monitor: isize) -> bool {
        self.shown.panel.as_ref().is_some_and(|p| p.monitor == monitor && (p.what == *w || matches!((&p.what, w), (What::Quick(_), What::Quick(_)))))
    }

    // Things that happen to the user.

    fn notes(&mut self, e: notify::Event) {
        if self.to.notes.is_none() {
            // Read before they were switched off.
            return;
        }
        match e {
            notify::Event::Access(a) => self.st.notes_access = a,
            notify::Event::All(v, new) => {
                self.st.notes = v;
                // Pictures of people go when their messages do.
                let notes = &self.st.notes;
                self.st.icons.borrow_mut().retain(|k, _| k.strip_prefix(FACE).is_none_or(|p| notes.iter().any(|n| n.face.as_ref().is_some_and(|f| f.path == p))));
                let fresh: Vec<_> = self.st.notes.iter().filter(|n| new.contains(&n.id) && !self.st.cfg.alerts.muted.contains(&n.aumid)).cloned().collect();
                for n in fresh.into_iter().rev() {
                    if n.rings && wins::NO_BANNERS.load(Relaxed) {
                        // Answering a call or stopping an alarm takes the buttons of Windows.
                        wins::show_banner();
                        continue;
                    }
                    self.toast(n);
                }
                self.tidy_notes();
            }
        }
        self.dirty |= topic::NOTES;
    }
    pub fn quiet(&self) -> bool {
        self.st.cfg.alerts.do_not_disturb || self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none())
    }
    /// Let the pill say something.
    pub fn toast(&mut self, n: notify::Note) {
        // The same thing said twice: by a program and by the phone, or as a balloon that Windows
        // turns into a notification.
        let text = format!("{}\n{}", n.title, n.body);
        let again = self.said.0 == text && self.said.1.elapsed() < Duration::from_secs(4);
        self.said = (text, Instant::now());
        if again || self.told_by_shot(&n.aumid) {
            return;
        }
        // The agents of T3 Code are told about by `agents`, which knows the thread.
        if self.st.cfg.alerts.agents != Agents::Off && self.st.t3().is_some_and(|a| a.id == self.st.sender(&n)) {
            return;
        }
        let secs = Duration::from_secs(self.st.cfg.alerts.seconds as u64);
        if self.st.cfg.alerts.codes {
            if let Some(d) = smooth_core::codes::find(&format!("{}\n{}", n.title, n.body)) {
                let from = if n.title.is_empty() { n.app.clone() } else { n.title.clone() };
                self.keep(StashKind::Code { code: d.clone(), from: from.clone() });
                let copied = self.st.cfg.alerts.copy_codes && self.copy(&d);
                self.st.code = Some(Code { digits: d, from, copied, until: Instant::now() + if copied { secs } else { CODE } });
                self.dirty |= topic::PILL;
                return;
            }
        }
        if self.st.cfg.alerts.in_pill && !self.quiet() {
            self.st.tell(n, secs);
            self.dirty |= topic::NOTES;
        }
    }
    /// A message of our own.
    pub fn say(&mut self, title: &str, body: &str) {
        let n = notify::Note { id: 0, app: smooth_core::APP.into(), aumid: String::new(), title: title.into(), body: body.into(), at: util::now(), face: None, link: None, rings: false };
        // This is an answer to something, so whatever else is on show goes on after it.
        if let Some(t) = self.st.toast.take().filter(|t| t.note.id != 0 && t.until > Instant::now()) {
            self.st.waiting.push_front(t);
        }
        self.st.toast = Some(Toast::new(n, Duration::from_secs(self.st.cfg.alerts.seconds as u64)));
        crate::uia::announce(self, &format!("{title} {body}"));
        self.dirty |= topic::NOTES;
    }
    /// Whether the tray icons are shown in a panel, which has the keyboard. On the bar they leave it where it is.
    fn tray_in_panel(&self) -> bool {
        self.panel() == Some(&What::Quick(Quick::Main))
    }
    /// A tray app can only take focus for its menu if the foreground app grants it. Until the menu is gone the bar stays
    /// below it.
    pub fn begin_tray_menu(&mut self, input: isize, window: isize, pid: u32) {
        if pid == 0 || self.run.hands_off {
            return;
        }
        let panel = self.tray_in_panel();
        if panel && wins::foreground() != input {
            win::focus(input);
        }
        self.tray_menu = Some(TrayMenu { window, pid, input, focus: MenuFocus::Waiting });
        // On the bar nothing waits to be closed, so a slow program may take its time.
        self.later(Tick::TrayMenu, if panel { 500 } else { 3000 });
    }

    pub fn resume_tray_input(&mut self, input: isize) {
        if !self.run.hands_off && self.tray_in_panel() && self.tray_menu.as_ref().is_some_and(|menu| menu.input == input) && wins::foreground() != input {
            win::focus(input);
        }
    }

    /// Is the menu of a tray icon open, or about to be? The bar does not leave from under it.
    fn in_tray_menu(&self) -> bool {
        self.tray_menu.as_ref().is_some_and(|m| matches!(m.focus, MenuFocus::Waiting) || wins::menu_of(m.pid, |h| self.st.wins.iter().any(|w| w.hwnd == h)))
    }
    fn clear_tray_menu(&mut self) {
        self.tray_menu = None;
        self.cancel(Tick::TrayMenu);
    }

    fn tray_foreground(&mut self, settled: bool) {
        let Some(menu) = &mut self.tray_menu else { return };
        let front = wins::foreground();
        let foreground = if front == menu.input {
            Foreground::Panel
        } else if wins::pid(util::hwnd(front)) == menu.pid {
            Foreground::Owner
        } else {
            Foreground::Elsewhere
        };
        match menu.focus.change(foreground, settled, wins::exists(menu.window)) {
            tray_menu::Action::KeepWaiting => {}
            tray_menu::Action::TrackOwner => {
                menu.focus = MenuFocus::App;
                self.cancel(Tick::TrayMenu);
            }
            tray_menu::Action::WaitForExit => self.later(Tick::TrayMenu, 120),
            tray_menu::Action::Clear => self.clear_tray_menu(),
            tray_menu::Action::Close => self.close(false),
            tray_menu::Action::Restore => {
                let input = menu.input;
                self.clear_tray_menu();
                if self.tray_in_panel() {
                    win::focus(input);
                }
            }
        }
    }

    fn tray(&mut self, e: tray::Event) {
        match e {
            tray::Event::Icons(v) => {
                let mut icons = self.st.icons.borrow_mut();
                icons.retain(|k, _| !k.starts_with("tray:"));
                for (i, t) in v.iter().enumerate() {
                    let b = t.image.as_ref().map(|p| Bitmap::new(p.w, p.h, p.bgra.clone()));
                    icons.insert(format!("tray:{i}"), b);
                }
                drop(icons);
                self.st.tray = v;
                self.dirty |= topic::TRAY;
            }
            tray::Event::Balloon { hwnd, title, body } => {
                let exe = self.st.tray.iter().find(|i| i.hwnd == hwnd).and_then(|i| util::process_path(tray::owner_pid(i))).unwrap_or_default();
                let id = self.st.apps.iter().find(|a| a.target.eq_ignore_ascii_case(&exe)).map_or(exe, |a| a.id.clone());
                if !self.st.cfg.alerts.muted.contains(&id) {
                    let app = self.st.app_name(&id);
                    self.toast(notify::Note { id: 0, app, aumid: id, title, body, at: util::now(), face: None, link: None, rings: false });
                }
            }
        }
    }
    /// Say when a limit is nearly used up, and when it is back.
    fn limits(&mut self) {
        let now = util::now();
        let seats = usage::seats(&self.st.cfg.ai, &self.st.accounts);
        let mut news = vec![];
        for (p, seat) in self.st.accounts.iter().zip(seats) {
            for w in &p.windows {
                let is = w.current(now);
                let was = self.used_up.insert((p.id.clone(), w.label.clone(), w.length), is.used);
                if let Some(t) = was.and_then(|was| usage::turn(was, is.used)).filter(|_| seat != Seat::Hidden) {
                    news.push((p.name.clone(), t, is));
                }
            }
        }
        if self.st.cfg.ai.warn && !self.quiet() {
            for (name, t, w) in news {
                let what = crate::views::widgets::window_name(&w);
                let limit = |used| crate::views::bar::limit(&self.st.cfg.ai, used);
                match t {
                    Turn::NearlyOut if w.resets_at > now => self.say(
                        &format!("{name}: {}", tr("limit nearly used up")),
                        &format!("{what}: {}, {}", limit(w.used), tr("resets in {}").replace("{}", &smooth_core::i18n::span(w.resets_at - now))),
                    ),
                    Turn::NearlyOut => self.say(&format!("{name}: {}", tr("limit nearly used up")), &format!("{what}: {}", limit(w.used))),
                    Turn::Fresh => self.say(&format!("{name}: {}", tr("limit is back")), &what),
                }
            }
        }
    }
    /// Agents have moved on. What matters most is told, unless the user is looking at T3 Code anyway.
    fn agents(&mut self, now: Option<Vec<Agent>>) {
        let was = std::mem::replace(&mut self.st.agents, now);
        self.dirty |= topic::APPS | topic::PILL;
        let (Some(was), Some(now)) = (was, &self.st.agents) else { return };
        let mut news = smooth_core::agents::news(&was, now);
        news.retain(|a| a.phase.wanted(self.st.cfg.alerts.agents));
        let Some(a) = news.into_iter().max_by_key(|a| (a.phase.waits(), a.phase == Phase::Failed)).cloned() else { return };
        let app = self.st.t3().map_or(String::new(), |a| a.id.clone());
        let looking = !app.is_empty() && self.st.owner.get(&self.st.active) == Some(&app);
        if looking || self.quiet() {
            return;
        }
        let body = [crate::views::bar::doing(a.phase), a.project.as_str()].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" · ");
        self.say(&a.title, &body);
        if let Some(t) = &mut self.st.toast {
            (t.note.app, t.note.aumid, t.to) = ("T3 Code".into(), app, To::Thread(a.id));
        }
    }
    // New versions.

    /// The first moments of this copy. If it is an update, or one that had to be taken back, that is worth a word.
    fn arrived(&mut self) {
        let kept = file("timer.json");
        if kept.exists() {
            let t: KeptTimer = store::load(&kept);
            let _ = std::fs::remove_file(kept);
            if let Some(ms) = t.now(util::now()) {
                let left = Duration::from_millis(ms as u64);
                self.st.timer = Some(Timer { total: t.total, ends: Instant::now() + left, paused: t.paused.then_some(left), focus: t.focus });
            }
        }
        let was = self.memory.clone();
        let own = Version::own();
        let news = self.memory.begin(own);
        if self.memory != was {
            crate::install::refresh();
            let _ = store::save(&crate::update::memory_file(), &self.memory);
        }
        // Whoever has just updated may ask at once what is new. Otherwise there is no hurry, and maybe no network yet.
        self.after(Tick::Update, if news == Some(News::Updated) { 1000 } else { 40_000 });
        // By then the old copy has seen that this one is well.
        self.after(Tick::Clean, 40_000);
        let own = own.to_string();
        match news {
            Some(News::Updated) => self.say_update(&tr("Smooth is now {}").replace("{}", &own), tr("Click to see what is new")),
            Some(News::Failed(v)) => self.say_update(&tr("Smooth {} did not start").replace("{}", &v), &tr("So this is {} again").replace("{}", &own)),
            None => {}
        }
    }
    /// A word about a version; a click on it shows more.
    fn say_update(&mut self, title: &str, body: &str) {
        self.say(title, body);
        if let Some(t) = &mut self.st.toast {
            t.to = To::Update;
            t.until += Duration::from_secs(6);
        }
    }
    pub fn look_for_update(&mut self) {
        if !self.st.update.busy() {
            self.st.update.stage = Stage::Looking;
            self.dirty |= topic::UPDATE;
            crate::update::look(&self.link);
        }
    }
    /// Fetch the new version and go on as that one.
    pub fn update(&mut self, unasked: bool) {
        if let (Some(r), false) = (self.st.update.newer().cloned(), self.st.update.busy()) {
            self.unasked = unasked;
            self.st.update.stage = Stage::Fetching(0.0);
            self.dirty |= topic::UPDATE;
            crate::update::fetch(&self.link, r, self.run.trial);
        }
    }
    /// Whether the new version, if there is one, comes without a click.
    fn comes_alone(&self) -> bool {
        let g = &self.st.cfg.general;
        g.updates && g.auto_update && !self.run.trial && !self.run.hands_off && self.st.update.newer().is_some_and(|r| self.memory.trusts(r.version))
    }
    /// The bar is gone for a second or two, so nobody should be in the middle of something with it.
    fn install_alone(&mut self) {
        if !self.comes_alone() || self.st.update.busy() {
            return;
        }
        let focus = self.st.timer.as_ref().is_some_and(|t| t.focus && t.paused.is_none());
        let calm = !self.game && !focus && self.panel().is_none() && self.st.toast.is_none() && self.st.code.is_none() && wins::fullscreen(wins::foreground()).is_none();
        if calm {
            self.update(true);
        } else {
            self.after(Tick::Install, 30_000);
        }
    }
    fn newest(&mut self, a: Answer) {
        let u = &mut self.st.update;
        if u.busy() {
            return;
        }
        let asked = u.stage == Stage::Looking;
        u.stage = Stage::Rest;
        match a {
            Answer::Newest(r) => (u.release, u.looked) = (Some(r), Some(util::local_now())),
            Answer::Nothing => u.looked = Some(util::local_now()),
            Answer::Silence => {
                if asked {
                    u.stage = Stage::Failed(tr("GitHub does not answer").into());
                }
                self.later(Tick::Update, 30 * 60_000);
            }
        }
        self.dirty |= topic::UPDATE;
        // Told once for each version, and not while somebody wants quiet. A later look tells it then.
        let Some(v) = self.st.update.newer().map(|r| r.version) else { return };
        let looking = asked || matches!(self.panel(), Some(What::Update));
        let alone = self.comes_alone();
        if alone {
            // Long enough to read that it is coming.
            self.later(Tick::Install, 20_000);
        }
        if (looking || !self.quiet() && !self.game) && self.memory.tell(v) {
            let _ = store::save(&crate::update::memory_file(), &self.memory);
            if looking {
                return;
            }
            self.say_update(&tr("Smooth {} is here").replace("{}", &v.to_string()), if alone { tr("It installs by itself in a moment") } else { tr("Click to see what is new") });
        }
    }
    /// A timer goes on in the next copy.
    fn keep_timer(&self) {
        if let Some(t) = &self.st.timer {
            let t = KeptTimer { total: t.total, left: t.left().as_millis() as i64, at: util::now(), paused: t.paused.is_some(), focus: t.focus };
            let _ = store::save(&file("timer.json"), &t);
        }
    }

    fn timer_done(&mut self) {
        let Some(t) = self.st.timer.take() else { return };
        unsafe {
            let _ = windows::Win32::System::Diagnostics::Debug::MessageBeep(MB_ICONASTERISK);
        }
        let len = smooth_core::i18n::exact(t.total);
        self.say(if t.focus { tr("Focus is over") } else { tr("Time is up") }, &len);
        // Behind something else, or with nobody there, it waits until it has been on the pill for its whole time.
        let unseen = !(self.pill_seen() && self.st.pill() == Pill::Toast);
        if let Some(toast) = self.st.toast.as_mut() {
            toast.unseen = unseen;
        }
        self.dirty |= topic::TIMER;
    }

    // Settings and files.

    /// Change the settings and do whatever follows from the change.
    pub fn set(&mut self, f: impl FnOnce(&mut Config)) {
        let was = self.st.cfg.clone();
        f(&mut self.st.cfg);
        self.st.cfg.repair();
        let now = self.st.cfg.clone();
        if was == now {
            return;
        }
        self.unsaved.config = true;
        self.after(Tick::Save, 400);
        if was.look.animated_wallpaper != now.look.animated_wallpaper {
            // Large pictures are only kept for the one that moves.
            self.wallpaper();
        }
        if was.look != now.look || was.general.language != now.general.language {
            if was.look.font != now.look.font {
                self.gfx.shared.set_family(&now.look.font);
            }
            self.look();
            if was.look.glass != now.look.glass {
                self.wallpaper();
            }
            self.after(Tick::Restyle, 25);
        }
        if was.general.size != now.general.size || was.bar.edge != now.bar.edge || was.bar.all_screens != now.bar.all_screens {
            let open = self.shown.panel.clone();
            self.start_over();
            // Stay in the settings while trying things out.
            if let Some(p) = open {
                self.open(p.what, Some(p.monitor), None);
            }
        }
        let g = |c: &Config| {
            let g = &c.general;
            (g.replace_taskbar, g.persistence, g.win_key, g.alt_tab, g.media_keys, g.clips_key && c.feeds.clipboard, c.home.notifications, c.bar.reserve_space, c.bar.hide)
        };
        if was.general.persistence && !now.general.persistence {
            util::thread("persistence", || crate::install::sync_persistence(false));
            self.st.autostart = crate::install::autostart();
        } else if !was.general.persistence && now.general.persistence {
            self.st.cfg.general.replace_taskbar = true;
            let _ = crate::install::set_autostart(true);
            util::thread("persistence", || crate::install::set_logon_task(true));
            self.st.autostart = crate::install::autostart();
        } else if was.general.replace_taskbar && !now.general.replace_taskbar && now.general.persistence {
            self.st.cfg.general.persistence = false;
            util::thread("persistence", || crate::install::sync_persistence(false));
            self.st.autostart = crate::install::autostart();
        }
        if was.bar.dynamic_island != now.bar.dynamic_island || was.bar.adaptive_island != now.bar.adaptive_island {
            self.reserve();
            self.look_around();
        }
        if g(&was) != g(&now) {
            self.take_over();
            self.look_around();
        }
        if !now.alerts.shots || !now.feeds.clipboard {
            self.drop_shot();
        }
        if was.weather.town != now.weather.town {
            self.st.weather = None;
            self.st.towns.clear();
            self.later(Tick::Weather, 0);
        }
        if was.feeds.calendars != now.feeds.calendars {
            self.st.events.clear();
            self.later(Tick::Calendars, 0);
        }
        if now.reads_notifications() != self.to.notes.is_some() {
            self.to.notes(notify::Cmd::Stop);
            self.to.notes = now.reads_notifications().then(|| notify::start(self.link.post(Msg::Notes)));
            self.st.notes.clear();
            self.st.notes_access = Default::default();
        }
        if was.alerts.agents != now.alerts.agents {
            self.after(Tick::Agents, 0);
        }
        if was.ai != now.ai {
            self.after(Tick::Limits, 0);
        }
        if was.frames != now.frames || was.games != now.games {
            self.dress();
        }
        if now.general.updates && !was.general.updates {
            self.look_for_update();
        }
        if now.general.auto_update && !was.general.auto_update {
            self.later(Tick::Install, 20_000);
        }
        if was.feeds.github != now.feeds.github {
            self.st.github.clear();
            self.later(Tick::Github, 0);
        }
        if was.games.exes != now.games.exes {
            self.apps_at = None;
            self.refresh_apps();
        }
        let sorted = |b: &smooth_core::config::Bar| (b.groups.clone(), b.smart_groups, b.loose_apps.clone());
        if was.bar.pins != now.bar.pins || was.bar.hidden_apps != now.bar.hidden_apps || sorted(&was.bar) != sorted(&now.bar) {
            self.windows();
        }
        if was.bar.pins != now.bar.pins || was.bar.start_pins != now.bar.start_pins {
            crate::search::pins_changed(&mut self.st);
        }
        if (was.bar.order != now.bar.order || was.bar.disk != now.bar.disk) && now.bar.order.contains(&Island::Disk) {
            self.later(Tick::Stats, 0);
        }
        if was.bar.icons != now.bar.icons || was.bar.magnify != now.bar.magnify || was.bar.icon_size != now.bar.icon_size {
            self.after(Tick::Restyle, 0);
        }
        self.dirty = topic::ALL;
    }

    pub fn save(&mut self) {
        let u = std::mem::take(&mut self.unsaved);
        let st = &self.st;
        let mut ok = true;
        if u.config {
            ok &= st.cfg.save(&file("config.toml")).is_ok();
        }
        if u.todos {
            ok &= store::save(&file("todos.json"), &st.todos).is_ok();
        }
        if u.own {
            ok &= store::save(&file("events.json"), &st.own).is_ok();
        }
        if u.stash {
            ok &= store::save(&file("stash.json"), &st.stash).is_ok();
        }
        if u.screen {
            ok &= store::save(&file("screen.json"), &st.screen).is_ok();
        }
        if !ok {
            // The disk may be full or busy; what is not written yet is not forgotten.
            self.unsaved = u;
            self.later(Tick::Save, 30_000);
        }
    }

    pub fn quit(&mut self) {
        crate::guard::mark_user_quit();
        self.quit = true;
    }
    fn leave(&mut self) {
        self.frames.give_back();
        self.screen_time();
        self.save();
        audio::stop_listening();
        keys::stop();
        tray::stop();
        self.screens.clear();
        if !self.run.trial {
            taskbar::give_back(Duration::from_secs(2));
        }
    }

    // For the parts of the program that live in other files.

    pub fn link_host(&self) -> isize {
        self.host
    }
    /// Whose keyboard it was before a panel took it, or 0.
    pub fn before(&self) -> isize {
        self.before
    }
}

/// How long the pointer rests, in milliseconds, before a player counts as being watched.
const RESTS: u32 = 2500;
/// Whether the pointer is where it was, but for the trembling of a sensitive mouse.
fn still(a: (i32, i32), b: (i32, i32)) -> bool {
    (a.0 - b.0).abs() <= 4 && (a.1 - b.1).abs() <= 4
}

/// Milliseconds from a song's position to its next whole second, a little late so that it is there.
fn next_second_ms(position: f64) -> u64 {
    ((1.0 - position.fract()) * 1000.0) as u64 + 15
}

/// Whether Smooth should step aside for a game.
/// While already stepped aside, keep hands off as long as a native Windows shell overlay (Start
/// menu, Search, Task View) holds foreground focus so a second `Win` press closes the native menu
/// instead of opening Smooth's bar and Start menu underneath it.
fn step_aside_game(enabled: bool, was_game: bool, covered: bool, front_is_game: bool, front_is_shell_overlay: bool) -> bool {
    enabled && (covered && front_is_game || was_game && front_is_shell_overlay)
}

/// Start the interface and stay in it until the end.
pub fn start(run: Run) -> Result<()> {
    unsafe { RoInitialize(RO_INIT_SINGLETHREADED)? };
    // Animations need it for as long as the thread runs.
    let _queue =
        unsafe { CreateDispatcherQueueController(DispatcherQueueOptions { dwSize: size_of::<DispatcherQueueOptions>() as u32, threadType: DQTYPE_THREAD_CURRENT, apartmentType: DQTAT_COM_STA })? };
    // For dragging things onto the bar.
    unsafe { windows::Win32::System::Ole::OleInitialize(None)? };
    App::new(run)?.main_loop();
    Ok(())
}

/// Black vanishes in a dark window. There the island is a little lighter than what is around it,
/// and of the same hue.
fn island_tone(c: [u8; 3]) -> Option<Color> {
    let [r, g, b] = c.map(|v| v as f32 / 255.0);
    let light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
    (light < 0.17).then(|| Color { r, g, b, a: 1.0 }.mix(Color::WHITE, 0.065))
}

fn active_levels(listening: bool, playing: bool, incoming: [f32; os::audio::BANDS]) -> Option<[f32; os::audio::BANDS]> {
    (listening && playing).then_some(incoming)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_trembling_mouse_does_not_end_a_video() {
        assert!(still((500, 500), (503, 496)));
        assert!(!still((500, 500), (505, 500)));
        assert!(!still((500, 500), (500, 440)));
    }
    #[test]
    fn a_bar_next_to_a_game_is_still_measured() {
        assert_eq!(measure_every(true, false, true, 30), Some(5000));
        assert_eq!(measure_every(true, false, false, 30), Some(2000));
        assert_eq!(measure_every(false, true, true, 30), Some(1000));
        assert_eq!(measure_every(false, false, true, 30), None);
    }
    /// Such as when Win brings the bar back over a game.
    #[test]
    fn old_numbers_are_replaced_at_once() {
        assert_eq!(measure_every(true, false, true, 0), Some(0));
        assert_eq!(measure_every(true, false, true, 1), Some(250));
        assert_eq!(measure_every(true, false, true, 2), Some(5000));
    }

    #[test]
    fn step_aside_survives_native_start_menu_until_focus_leaves() {
        // Enter game mode when a fullscreen game covers a screen.
        assert!(step_aside_game(true, false, true, true, false));
        // Native Start opens over a borderless fullscreen game (still covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, true, false, true));
        // Native Start opens after an exclusive fullscreen game minimizes (not covered) -> stay stepped aside.
        assert!(step_aside_game(true, true, false, false, true));
        // Focus leaves native Start for the desktop or a regular app -> exit game mode.
        assert!(!step_aside_game(true, true, false, false, false));
        assert!(!step_aside_game(true, true, true, false, false));
        // Native Start opened outside a game (or over a non-game fullscreen video) -> never enter game mode.
        assert!(!step_aside_game(true, false, false, false, true));
        assert!(!step_aside_game(true, false, true, false, true));
        // Disabling the setting exits game mode immediately even while native Start is open.
        assert!(!step_aside_game(false, true, true, true, false));
        assert!(!step_aside_game(false, true, true, false, true));
    }
    #[test]
    fn stale_levels_after_pause_are_ignored() {
        let live = [0.7, 0.5, 0.9, 0.4, 0.6];
        assert_eq!(active_levels(true, true, live), Some(live));
        assert_eq!(active_levels(false, false, live), None);
        assert_eq!(active_levels(true, false, live), None);
        assert_eq!(active_levels(false, true, live), None);
    }
    fn bat(percent: u8, charging: bool, plugged: bool, saver: bool, minutes: Option<u32>) -> power::Battery {
        power::Battery { percent, charging, plugged, saver, minutes }
    }

    #[test]
    fn song_digits_move_on_at_the_whole_second() {
        assert_eq!(next_second_ms(3.25), 765);
        assert!((15..=20).contains(&next_second_ms(3.999)));
        assert_eq!(next_second_ms(0.0), 1015);
    }

    #[test]
    fn power_source_changed_tracks_ac_saver_and_presence() {
        let dc = Some(bat(80, false, false, false, Some(240)));
        let ac = Some(bat(80, false, true, false, Some(240)));
        assert!(power_source_changed(dc, ac));
        assert!(power_source_changed(ac, dc));

        let dc_saver = Some(bat(80, false, false, true, Some(240)));
        assert!(power_source_changed(dc, dc_saver));
        assert!(power_source_changed(dc_saver, dc));

        assert!(power_source_changed(None, dc));
        assert!(power_source_changed(dc, None));
    }

    #[test]
    fn power_source_changed_ignores_level_charging_or_none() {
        let base = Some(bat(80, false, false, false, Some(240)));
        assert!(!power_source_changed(base, Some(bat(79, false, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(80, false, false, false, Some(230)))));
        assert!(!power_source_changed(base, Some(bat(80, true, false, false, Some(240)))));
        assert!(!power_source_changed(base, Some(bat(81, true, false, false, None))));
        assert!(!power_source_changed(None, None));
    }
}
