//! Everything the interface can show, and everything it can ask for.
use smooth_compose::Bitmap;
use smooth_core::agents::{Agent, Phase};
use smooth_core::bubble::Level;
use smooth_core::color::{Color, Palette};
use smooth_core::config::{Agents, AppsOn, Config, Island};
use smooth_core::date::{minutes, Date};
use smooth_core::edit::TextBox;
use smooth_core::feeds::{Town, Weather};
use smooth_core::groups::{self, Entry, Group, Theme};
use smooth_core::i18n::tr;
use smooth_core::ics::Event;
use smooth_core::release::{Release, Version};
use smooth_core::service::Service;
use smooth_core::stash::{Sort, Stash};
use smooth_core::store::{OwnEvent, ScreenTime, Todo};
use smooth_core::tasks::Task;
use smooth_core::usage::Plan;
use smooth_core::Rect;
use smooth_platform as os;
use smooth_platform::image::Pixels;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

/// Something that can be shown in a piece of glass.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    Island(Island),
    Home,
    Start,
    Code,
    /// What was copied, to choose from.
    Clips,
    /// The screenshot that was just taken.
    Shot,
    /// A new version, and what is new in it.
    Update,
    Switcher,
    Quick(Quick),
    Widget(Island),
    Weather,
    /// The windows of one app.
    Windows(String),
    /// The apps of a group on the bar.
    Group(u32),
    /// One of them on the pointer.
    Lifted(String),
    /// One of them, taken from there by the pointer.
    Carried(isize),
    Menu(Menu),
    Tip(String),
    Settings(Page),
    Welcome(u8),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Quick {
    Main,
    Tray,
    Wifi,
    Bluetooth,
    Sound,
    Power,
    Smooth,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Menu {
    App(String),
    Group(u32),
    StartApp(String),
    /// Asks first: many uninstallers do not.
    Uninstall(String),
    File(String),
    Bar,
    Power,
    /// The languages to choose from.
    Language,
    Stash(u64),
    /// A program that may have nothing but its icon in the notification area.
    Tray(Option<u32>, String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Page {
    General,
    Look,
    Bar,
    Home,
    Search,
    Alerts,
    Keys,
    Ai,
    Feeds,
    Privacy,
    About,
}
impl Page {
    pub const ALL: [Page; 11] = [Page::General, Page::Look, Page::Bar, Page::Home, Page::Search, Page::Alerts, Page::Keys, Page::Ai, Page::Feeds, Page::Privacy, Page::About];
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Tab {
    #[default]
    Stash,
    Todo,
    Notes,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Field {
    Search,
    Todo,
    Agenda,
    Timer,
    WifiPassword,
    Town,
    Github,
    Calendar,
    /// A file or address with limits.
    Limits,
    Name,
    Font,
    Filter,
    /// The search in what was copied.
    Clips,
    /// The name of a group.
    Group,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Slide {
    Volume,
    Brightness(isize),
    App(String),
    Seek,
    Tint,
    IconSize,
    SparkleDuration,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Session {
    Lock,
    Sleep,
    SignOut,
    Restart,
    ShutDown,
}

/// A change to the settings.
pub type Change = Rc<dyn Fn(&mut Config)>;

/// Which programs of Claude tell its limits. Claude Code has to be connected; the app is read as well then.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Claude {
    Off,
    App,
    Code,
}

/// What happens when something is clicked.
#[derive(Clone)]
pub enum Act {
    None,
    Open(What),
    Toggle(What),
    Close,
    App(String),
    Windows(String),
    Launch(String),
    Category(Option<os::apps::Kind>),
    /// List the programs by what they take of this part of the graphics card.
    GpuPart(os::stats::Gpu),
    Admin(String),
    NewWindow(String),
    Pin(String),
    Unpin(String),
    StartPin(String, bool),
    Uninstall(String),
    HideApp(String),
    /// Give a group another name.
    Rename(u32),
    /// Put its apps back on the bar.
    Ungroup(u32),
    TakeOut(String),
    ChooseIcon(String),
    ResetIcon(String),
    CloseApp(String),
    EndTask(String),
    EndProcess(u32),
    Window(isize),
    ShowDesktop,
    CloseWindow(isize),
    Media(os::media::Cmd),
    /// Mute or deafen in that window of Discord: on or off.
    Discord(isize, os::discord::Action, bool),
    Timer(i64),
    Focus,
    TimerPause,
    TimerStop,
    /// So many seconds more for the timer that runs.
    TimerAdd(i64),
    Tab(Tab),
    /// Copy it and put it where the user was writing.
    Paste(u64),
    StashCopy(u64),
    StashPin(u64),
    StashDelete(u64),
    StashClear,
    Sort(Sort),
    /// Draw on a picture.
    Edit(String),
    TodoDone(usize),
    TodoDelete(usize),
    NoteOpen(u32),
    /// Show a thread of T3 Code.
    Agent(String),
    NoteDismiss(u32),
    /// Show all of one sender, or only the newest again.
    NoteGroup(String),
    /// Clear everything of one sender.
    NotesFrom(String),
    NotesClear,
    /// The home panel with the notifications in front.
    Notes,
    CopyCode,
    Day(Date),
    Month,
    EventDelete(usize),
    Field(Field),
    Submit(Field),
    Slide(Slide),
    Result(usize),
    Session(Session),
    Wifi(bool),
    RefreshWifi,
    Bluetooth(bool),
    NightLight,
    Connect(String, bool),
    Disconnect,
    Output(String),
    Mixer,
    Mute,
    /// Mute all microphones, or none.
    Mic(bool),
    MuteApp(String, bool),
    /// Mute the app with this window, or let it be heard again.
    Hush(isize),
    /// The microphone in Discord, or with `true` all of its sound.
    Call(bool),
    Mode(os::power::Mode),
    Plan(u128),
    /// Minutes until the screen goes dark; 0 for never.
    ScreenOff(u32),
    /// The same for sleep.
    SleepAfter(u32),
    Tray(usize),
    TrayMenu(usize),
    Wallpaper(String),
    ScreenDay(i64),
    Url(String),
    Reveal(String),
    Copy(String),
    Town(Town),
    Set(Change),
    Autostart(bool),
    Persistence(bool),
    RestartSmooth,
    ClaudeSignIn,
    Claude(Claude),
    /// Ask for a new version now.
    LookForUpdate,
    Update,
    ColorPicker,
    Quit,
    RestartExplorer,
}

#[derive(Clone, Debug, PartialEq)]
pub enum IconRef {
    Glyph(char),
    App(String),
    File(String),
}

#[derive(Clone)]
pub struct Hit {
    pub title: String,
    pub sub: String,
    pub icon: IconRef,
    pub act: Act,
    pub kind: &'static str,
    /// Further things to do: glyph, name, action.
    pub more: Vec<(char, &'static str, Act)>,
    pub score: i32,
}

#[derive(Clone, Debug)]
pub struct Timer {
    pub total: i64,
    pub ends: Instant,
    pub paused: Option<Duration>,
    pub focus: bool,
}
impl Timer {
    pub fn left(&self) -> Duration {
        self.paused.unwrap_or_else(|| self.ends.saturating_duration_since(Instant::now()))
    }
}

/// Something the pill says for a few seconds.
#[derive(Clone, Debug)]
pub struct Toast {
    pub note: os::notify::Note,
    pub until: Instant,
    /// How long it stays, once it is its turn.
    pub time: Duration,
    /// Earlier ones of the same conversation, which this one stands for.
    pub also: Vec<u32>,
    /// Where a click leads.
    pub to: To,
    /// Not on the pill yet: its time starts when it first shows, so a level in front cannot use it up.
    pub unseen: bool,
}
impl Toast {
    /// While others wait, nobody gets more than this.
    const SHORT: Duration = Duration::from_millis(2800);
    pub fn new(note: os::notify::Note, time: Duration) -> Self {
        Self { note, until: Instant::now() + time, time, also: vec![], to: To::Sender, unseen: false }
    }
    fn same(&self, n: &os::notify::Note) -> bool {
        !n.aumid.is_empty() && self.note.aumid == n.aumid && self.note.title == n.title
    }
    /// The next word of the same conversation.
    fn follow(&mut self, n: os::notify::Note) {
        self.also.push(self.note.id);
        self.note = n;
        self.until = Instant::now() + self.time;
    }
}
#[derive(Clone, Debug, PartialEq)]
pub enum To {
    /// Whoever sent it.
    Sender,
    /// A thread of T3 Code.
    Thread(String),
    Update,
}

/// What is known about new versions.
#[derive(Clone, Debug, Default)]
pub struct Update {
    /// The newest one, which may be the one that is running.
    pub release: Option<Release>,
    pub stage: Stage,
    /// When GitHub answered last, in local time.
    pub looked: Option<i64>,
}
#[derive(Clone, Debug, Default, PartialEq)]
pub enum Stage {
    #[default]
    Rest,
    Looking,
    Fetching(f32),
    /// In place; this copy is about to end.
    Ready,
    Failed(String),
}
impl Update {
    /// A version newer than this one.
    pub fn newer(&self) -> Option<&Release> {
        self.release.as_ref().filter(|r| r.version > Version::own())
    }
    pub fn busy(&self) -> bool {
        matches!(self.stage, Stage::Fetching(_) | Stage::Ready)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Code {
    pub digits: String,
    pub from: String,
    pub copied: bool,
    pub until: Instant,
}

/// A screenshot the pill has on offer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shot {
    pub id: u64,
    pub until: Instant,
    /// Its picture is still on the way there.
    pub away: bool,
}

/// What the pill is showing while closed; the first that applies.
#[derive(Clone, Debug, PartialEq)]
pub enum Pill {
    /// Agents that wait or work, when there is nothing else to tell.
    Agents,
    Level(Level),
    Toast,
    Shot,
    Code,
    Timer,
    Media,
    /// When it starts, and its title.
    Next(i64, String),
    Idle,
}

/// Adaptive display mode of the top-center Dynamic Island.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum IslandMode {
    /// Opened up: everything it has to say, and its controls.
    #[default]
    Full,
    /// At rest with free space behind it.
    Rest,
    /// Fits into a title bar.
    Compact,
    /// A sliver above tabs or text.
    Tucked,
}

/// One monitor can be showing tabs while another is on the desktop.
/// Yield immediately to an obstruction, but let a clear area settle before growing.
#[derive(Default)]
pub struct IslandContext {
    pub mode: IslandMode,
    /// How wide it may be there; None for as wide as it likes.
    pub room: Option<f32>,
    /// Its colour, where black would not be seen.
    pub tone: Option<Color>,
    relax: Option<(IslandMode, Instant)>,
    pub peek: bool,
    dwell: Option<(f32, f32, Instant)>,
    left: Option<Instant>,
    /// A mode that came while the pointer rests on it: taken once the pointer leaves.
    wanted: Option<IslandMode>,
}

impl IslandContext {
    pub fn adapt(&mut self, next: IslandMode, now: Instant) -> Option<Instant> {
        // Open under a pointer it keeps its shape, or the controls move away from it.
        if self.peek {
            self.wanted = (next != self.mode).then_some(next);
            return None;
        }
        self.wanted = None;
        if next < self.mode {
            let until = self.relax.filter(|p| p.0 == next).map_or(now + Duration::from_millis(260), |p| p.1);
            if now < until {
                self.relax = Some((next, until));
                return Some(until);
            }
        }
        self.relax = None;
        if next != self.mode {
            *self = Self { mode: next, room: self.room, tone: self.tone, ..Default::default() };
        }
        None
    }

    /// Nobody looks where the pointer is any more: it closes, in the mode that waited for that.
    pub fn close(&mut self) {
        if self.peek {
            *self = Self { mode: self.wanted.unwrap_or(self.mode), room: self.room, tone: self.tone, ..Default::default() };
        }
    }

    /// In a tab strip only a deliberate stop at the very edge should expand
    /// the pill. Once open, its controls are reachable all the way down.
    pub fn contains(&self, pill: Rect, x: f32, y: f32) -> bool {
        let bottom = if self.mode == IslandMode::Tucked && !self.peek { 4.0 } else { pill.bottom() };
        x >= pill.x && x < pill.right() && y >= 0.0 && y < bottom
    }

    /// The pointer must rest, not just cross a tab. While expanded the whole pill
    /// stays reachable, including a short trip outside its bounds.
    pub fn point(&mut self, at: Option<(f32, f32)>, now: Instant) -> bool {
        let before = self.peek;
        if let Some((x, y)) = at {
            self.left = None;
            if !self.peek {
                // With nothing behind it nobody is on the way to something else.
                let (still, wait) = if self.mode == IslandMode::Rest { (f32::MAX, 70) } else { (5.0, 150) };
                match self.dwell {
                    Some((px, py, since)) if (x - px).hypot(y - py) <= still => {
                        self.peek = now.duration_since(since) >= Duration::from_millis(wait);
                    }
                    _ => self.dwell = Some((x, y, now)),
                }
            }
        } else {
            self.dwell = None;
            if self.peek && now.duration_since(*self.left.get_or_insert(now)) >= Duration::from_millis(180) {
                self.peek = false;
                if let Some(next) = self.wanted.take().filter(|m| *m != self.mode) {
                    *self = Self { mode: next, room: self.room, tone: self.tone, ..Default::default() };
                }
            }
        }
        before != self.peek
    }
}

/// How long a paused player stays in the list of what plays.
const HELD: Duration = Duration::from_secs(30);

/// A transient the pointer is on, or has just left, stays this long after it.
pub const HOLD: Duration = Duration::from_millis(1200);
/// A pointer parked on the island for ever must not pin what it shows: resting this long, it lets go.
pub const HOLD_CAP: Duration = Duration::from_secs(20);
/// After the pill changes what it shows, a press this soon is not for the new content.
pub const SETTLE: Duration = Duration::from_millis(180);

/// When a transient due at `until` may end. `since` is when the pointer came to rest on the island,
/// `left` when it went away, and `held` whether a slider is being dragged, which holds for as long as it lasts.
pub fn hold_until(until: Instant, since: Option<Instant>, left: Option<Instant>, held: bool, now: Instant) -> Instant {
    if held {
        return until.max(now + HOLD);
    }
    if since.is_some_and(|s| now < s + HOLD_CAP) {
        return until.max(now + HOLD);
    }
    match left {
        Some(l) => until.max(l + HOLD),
        None => until,
    }
}

pub struct State {
    pub cfg: Config,
    pub look: os::util::SystemLook,
    pub pal: Palette,
    /// Taken from the wallpaper.
    pub accent: Color,
    /// Local time in seconds.
    pub now: i64,
    pub user: String,

    pub apps: Vec<os::apps::App>,
    pub category: Option<os::apps::Kind>,
    pub gpu_part: os::stats::Gpu,
    pub wins: Vec<os::wins::Win>,
    /// Window → app id.
    pub owner: HashMap<isize, String>,
    pub names: HashMap<String, String>,
    pub active: isize,
    pub attention: HashSet<isize>,
    pub tasks: Vec<Task>,
    pub order: Vec<String>,
    pub taskbar_pins: Vec<String>,
    /// The same pins as Windows keeps them.
    pub shortcuts: Vec<smooth_core::tasks::Shortcut>,
    pub icons: RefCell<HashMap<String, Option<Rc<Bitmap>>>>,
    pub wanted: RefCell<HashSet<String>>,

    pub track: Option<os::media::Track>,
    pub players: Vec<os::media::Player>,
    /// Players that were paused in our list. They stay there a while, so that they can go on.
    pub held: Vec<(u64, Instant)>,
    /// The switches of Discord, while its windows are looked at.
    pub discord: Option<os::discord::Voice>,
    pub cover: Option<(Arc<Pixels>, Rc<Bitmap>, Option<Color>)>,
    pub levels: [f32; os::audio::BANDS],
    pub sound: os::audio::Sound,
    pub mixer: bool,
    pub net: os::net::Net,
    pub battery: Option<os::power::Battery>,
    pub screens: Vec<os::power::Screen>,
    pub mode: Option<os::power::Mode>,
    pub night_light: Option<bool>,
    pub plans: Vec<os::power::Plan>,
    /// When the screen and the computer rest, with the power there is now.
    pub rests: Option<os::power::Rests>,
    pub in_use: os::privacy::InUse,

    pub stats: os::stats::Stats,
    pub cpu: VecDeque<f32>,
    pub gpu: VecDeque<f32>,
    pub traffic: VecDeque<(f32, f32)>,
    pub top: Vec<os::stats::Process>,

    pub notes: Vec<os::notify::Note>,
    pub notes_access: os::notify::Access,
    pub toast: Option<Toast>,
    /// What it says after that.
    pub waiting: std::collections::VecDeque<Toast>,
    /// Senders whose notifications are all shown.
    pub note_open: std::collections::HashSet<String>,
    /// The threads of T3 Code, once they are known.
    pub agents: Option<Vec<Agent>>,
    pub code: Option<Code>,
    pub shot: Option<Shot>,
    /// The volume or the brightness has just changed, and until when the pill says so.
    pub level: Option<(Level, Instant)>,
    /// It shows in the open song, where it was when it was changed, and not in a capsule of its own.
    level_in: bool,
    /// The brightness of the laptop's own panel, 0–1.
    pub light: f32,
    pub islands: HashMap<isize, IslandContext>,
    /// The services behind what plays, by player, title and artist. They are kept for as long as that plays:
    /// the page may go out of sight behind another tab.
    services: HashMap<(String, String, String), &'static Service>,
    /// The screen on whose Dynamic Island the pointer is, or whose slider it holds.
    pub pointed: Option<isize>,
    /// When the pointer came to rest on the island, and when it left it.
    pub pointed_since: Option<Instant>,
    pub pointed_left: Option<Instant>,
    /// What the pill shows, and since when it has shown that.
    pub pill_seen: Option<(Pill, Instant)>,
    /// How long the Dynamic Island shows the song that has just begun.
    pub track_until: Option<Instant>,
    pub tray: Vec<os::tray::Icon>,

    pub weather: Option<Weather>,
    pub towns: Vec<Town>,
    pub events: Vec<Event>,
    pub own: Vec<OwnEvent>,
    pub todos: Vec<Todo>,
    pub stash: Stash,
    pub screen: ScreenTime,
    pub accounts: Vec<Plan>,
    pub found: crate::jobs::Found,
    pub github: Vec<(Date, u8, u32)>,
    pub update: Update,
    pub wallpaper: Option<Rc<Bitmap>>,
    pub wallpapers: Vec<String>,
    pub recent: Vec<(String, String)>,
    pub timer: Option<Timer>,

    // The interface itself.
    pub tab: Tab,
    pub day: Date,
    pub month: bool,
    pub drafts: BTreeMap<Field, TextBox>,
    pub field: Option<Field>,
    pub results: Vec<Hit>,
    /// What the list of copied things shows, and which part of them.
    pub clips: Vec<u64>,
    pub sort: Sort,
    /// Which of them, in search, in that list and in the switcher.
    pub selected: usize,
    pub screen_day: i64,
    pub wifi_ask: Option<String>,
    /// The groups on the bar.
    pub folders: Vec<Group>,
    /// The group whose name is in the field.
    pub renaming: Option<u32>,
    /// What is dragged along the bar, and what would take it in if it were dropped now.
    pub holding: Option<String>,
    pub merge: Option<String>,
    /// The app that was lifted out of its group.
    pub lifted: Option<String>,
    pub switch: Vec<isize>,
    pub switch_hover: Option<isize>,
    pub monitor: isize,
    /// The main one of the screens with a bar.
    pub main: isize,
    pub claude_ready: bool,
    pub autostart: bool,
}

impl State {
    pub fn new(cfg: Config, look: os::util::SystemLook) -> State {
        let accent = smooth_core::color::rgb(0x7aa2f7);
        let now = os::util::local_now();
        State {
            pal: Palette::new(true, accent, cfg.look.tint),
            cfg,
            look,
            accent,
            now,
            user: String::new(),
            apps: vec![],
            category: None,
            gpu_part: Default::default(),
            wins: vec![],
            owner: Default::default(),
            names: Default::default(),
            active: 0,
            attention: Default::default(),
            agents: None,
            tasks: vec![],
            order: vec![],
            taskbar_pins: vec![],
            shortcuts: vec![],
            icons: Default::default(),
            wanted: Default::default(),
            track: None,
            players: vec![],
            held: vec![],
            discord: None,
            cover: None,
            levels: Default::default(),
            sound: Default::default(),
            mixer: false,
            net: Default::default(),
            battery: None,
            screens: vec![],
            mode: None,
            night_light: None,
            plans: vec![],
            rests: None,
            in_use: Default::default(),
            stats: Default::default(),
            cpu: Default::default(),
            gpu: Default::default(),
            traffic: Default::default(),
            top: vec![],
            notes: vec![],
            notes_access: Default::default(),
            toast: None,
            waiting: Default::default(),
            note_open: Default::default(),
            code: None,
            shot: None,
            level: None,
            level_in: false,
            light: 0.0,
            islands: HashMap::new(),
            services: HashMap::new(),
            pointed: None,
            pointed_since: None,
            pointed_left: None,
            pill_seen: None,
            track_until: None,
            tray: vec![],
            weather: None,
            towns: vec![],
            events: vec![],
            own: vec![],
            todos: vec![],
            stash: Default::default(),
            screen: Default::default(),
            accounts: vec![],
            found: Default::default(),
            github: vec![],
            update: Update::default(),
            wallpaper: None,
            wallpapers: vec![],
            recent: vec![],
            timer: None,
            tab: Tab::Stash,
            day: Date::of(now),
            month: false,
            drafts: Default::default(),
            field: None,
            results: vec![],
            clips: vec![],
            sort: Sort::All,
            selected: 0,
            screen_day: 0,
            wifi_ask: None,
            folders: vec![],
            renaming: None,
            holding: None,
            merge: None,
            lifted: None,
            switch: vec![],
            switch_hover: None,
            monitor: 0,
            main: 0,
            claude_ready: false,
            autostart: false,
        }
    }
    pub fn today(&self) -> Date {
        Date::of(self.now)
    }
    pub fn h24(&self) -> bool {
        use smooth_core::config::Clock;
        match self.cfg.general.clock {
            Clock::Auto => self.look.h24,
            Clock::H24 => true,
            Clock::H12 => false,
        }
    }
    pub fn clock(&self, minutes: i64) -> String {
        smooth_core::date::clock(minutes, self.h24())
    }
    pub fn bar_clock(&self) -> String {
        if self.cfg.general.clock_seconds {
            smooth_core::date::clock_seconds(self.now, self.h24())
        } else {
            self.clock(smooth_core::date::minutes(self.now))
        }
    }
    pub fn bar_clock_sample(&self) -> String {
        if self.cfg.general.clock_seconds {
            smooth_core::date::clock_seconds(20 * 3600 + 48 * 60 + 48, self.h24())
        } else {
            self.clock(20 * 60)
        }
    }
    pub fn draft(&self, f: Field) -> &str {
        self.drafts.get(&f).map_or("", |t| t.text.as_str())
    }
    /// Which of the listed clips to begin with: the one copied last. Those kept for good stand above
    /// it. In a search the best is always the first.
    pub fn newest(&self) -> usize {
        let kept = |id: &u64| self.stash.get(*id).is_some_and(|i| i.pinned);
        self.clips.iter().position(|id| !kept(id)).filter(|_| self.draft(Field::Clips).trim().is_empty()).unwrap_or(0)
    }
    /// The picture for an app or file, or nothing yet; a missing one is asked for.
    pub fn icon(&self, key: &str) -> Option<Rc<Bitmap>> {
        let resolved = self
            .cfg
            .bar
            .icons
            .get(key)
            .or_else(|| self.apps.iter().find(|a| !a.target.is_empty() && a.target.eq_ignore_ascii_case(key)).and_then(|a| self.cfg.bar.icons.get(&a.id)))
            .map_or(key, |s| s.as_str());
        let icons = self.icons.borrow();
        match icons.get(resolved) {
            Some(i) => i.clone(),
            None => {
                self.wanted.borrow_mut().insert(resolved.to_string());
                None
            }
        }
    }
    /// The app behind a notification. Some programs send theirs under a name of their own.
    pub fn sender(&self, n: &os::notify::Note) -> String {
        let (id, name) = (&n.aumid, &n.app);
        let under = |a: &str| id.strip_prefix(a).is_some_and(|r| r.starts_with('.'));
        let app = self.apps.iter().find(|a| a.id == *id).or_else(|| self.apps.iter().filter(|a| under(&a.id)).max_by_key(|a| a.id.len()));
        app.or_else(|| self.apps.iter().find(|a| !name.is_empty() && a.name == *name)).map_or(id, |a| &a.id).clone()
    }
    pub fn app_name(&self, id: &str) -> String {
        if let Some(a) = self.app(id) {
            return a.name.clone();
        }
        self.names.get(id).cloned().unwrap_or_else(|| os::util::file_stem(id))
    }
    pub fn app(&self, id: &str) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.id == id)
    }
    pub fn pins(&self) -> &[String] {
        self.cfg.bar.pins.as_deref().unwrap_or(&self.taskbar_pins)
    }
    /// Whether Smooth's own animations are enabled.
    pub fn animations_on(&self) -> bool {
        use smooth_core::config::Animations;
        match self.cfg.look.animations {
            Animations::On => true,
            Animations::Off => false,
            Animations::Auto => self.look.animations,
        }
    }
    pub fn adaptive_island(&self) -> bool {
        let b = &self.cfg.bar;
        b.dynamic_island && b.adaptive_island && b.edge == smooth_core::config::Edge::Bottom
    }
    pub fn island_visual(&self, monitor: isize) -> IslandMode {
        let Some(context) = self.islands.get(&monitor) else { return IslandMode::Full };
        // A new song introduces itself, but not over tabs or text.
        let song = || context.mode != IslandMode::Tucked && self.track_until.is_some_and(|t| t > Instant::now()) && self.pill() == Pill::Media;
        if context.peek || !self.adaptive_island() || self.transient_pill().is_some() || song() {
            IslandMode::Full
        } else {
            context.mode
        }
    }
    /// Whether the bar of a screen leaves out what is on the others.
    fn own_only(&self, monitor: isize) -> bool {
        let b = &self.cfg.bar;
        b.all_screens && (b.apps_on == AppsOn::Own || b.apps_on == AppsOn::MainAndOwn && monitor != self.main)
    }
    /// The app buttons of one screen.
    pub fn tasks_on(&self, monitor: isize) -> Vec<Task> {
        if !self.own_only(monitor) {
            return self.tasks.clone();
        }
        smooth_core::tasks::only(&self.tasks, monitor == self.main, |h| self.wins.iter().any(|w| w.hwnd == h && w.monitor == monitor))
    }
    /// The same with the groups they are in.
    pub fn entries(&self, monitor: isize) -> Vec<Entry> {
        groups::entries(&self.tasks_on(monitor), &self.folders)
    }
    /// What an app is for.
    pub fn theme(&self, id: &str) -> Option<Theme> {
        match self.app(id) {
            Some(a) if a.kind == os::apps::Kind::Game => Some(Theme::Games),
            _ => groups::theme(id, &self.app_name(id)),
        }
    }
    /// Find the groups for these apps and bring each together.
    pub fn sort_groups(&mut self, tasks: &mut [Task]) {
        let smart = self.cfg.bar.smart_groups;
        let shown: Vec<_> = tasks.iter().map(|t| (t.id.clone(), if smart { self.theme(&t.id) } else { None })).collect();
        self.folders = groups::folders(&self.cfg.bar, &shown);
        groups::gather(&mut self.order, &self.folders);
        tasks.sort_by_key(|t| self.order.iter().position(|o| *o == t.id));
    }
    pub fn folder_name(&self, id: u32) -> String {
        match self.folders.iter().find(|g| g.id == id).filter(|g| !g.name.is_empty()) {
            Some(g) => g.name.clone(),
            None => tr(Theme::of_group(id).map_or("Group", Theme::name)).into(),
        }
    }
    /// The picture on the bar that stands for an app: its own, or that of its group.
    pub fn stand_in(&self, id: &str) -> String {
        self.folders.iter().find(|g| g.apps.iter().any(|a| a == id)).map_or_else(|| id.into(), |g| groups::key(g.id))
    }
    /// The windows an app button of that screen stands for, front to back. If they are all elsewhere, those.
    pub fn windows_on(&self, id: &str, monitor: isize) -> Vec<&os::wins::Win> {
        let all: Vec<_> = self.wins.iter().filter(|w| self.owner.get(&w.hwnd).is_some_and(|o| o == id)).collect();
        let own: Vec<_> = all.iter().copied().filter(|w| w.monitor == monitor).collect();
        if own.is_empty() || !self.own_only(monitor) {
            all
        } else {
            own
        }
    }
    /// What else plays next to the track on show.
    pub fn others(&self) -> Vec<&os::media::Player> {
        let Some(t) = &self.track else { return vec![] };
        let held = |k| self.held.iter().any(|h| h.0 == k && h.1.elapsed() < HELD);
        let mut v: Vec<_> = self.players.iter().filter(|p| !p.app.eq_ignore_ascii_case(&t.app) && !p.title.is_empty() && (p.playing || held(p.key))).collect();
        v.truncate(3);
        v
    }
    /// Look which services play, after the players or the windows changed. Whether that made a difference.
    pub fn find_services(&mut self) -> bool {
        let own = self.track.iter().map(|t| (t.app.clone(), t.title.clone(), t.artist.clone()));
        let all: Vec<_> = own.chain(self.players.iter().map(|p| (p.app.clone(), p.title.clone(), p.artist.clone()))).collect();
        let windows: Vec<&str> = self.wins.iter().filter(|w| smooth_core::service::browser(w.exe.rsplit('\\').next().unwrap_or(""))).map(|w| w.title.as_str()).collect();
        let now = all
            .into_iter()
            .filter_map(|k| {
                let s = smooth_core::service::of(&k.0, &k.1, &k.2, windows.iter().copied()).or_else(|| self.services.get(&k).copied())?;
                Some((k, s))
            })
            .collect();
        let changed = self.services != now;
        self.services = now;
        changed
    }
    /// The service another player shows, if it is a browser.
    pub fn service_of(&self, p: &os::media::Player) -> Option<&'static Service> {
        self.services.get(&(p.app.clone(), p.title.clone(), p.artist.clone())).copied()
    }
    /// The service behind the track.
    pub fn service(&self) -> Option<&'static Service> {
        let t = self.track.as_ref()?;
        self.services.get(&(t.app.clone(), t.title.clone(), t.artist.clone())).copied()
    }
    /// Its logo stands in for a cover: without an artist there is only the one of the browser.
    pub fn logo(&self) -> Option<&'static Service> {
        self.service().filter(|_| self.track.as_ref().is_some_and(|t| t.artist.trim().is_empty()))
    }
    /// What plays, and what to say about it.
    pub fn playing(&self) -> (String, String) {
        let Some(t) = &self.track else { return Default::default() };
        let Some(s) = self.logo() else { return (t.title.clone(), t.artist.clone()) };
        let work = s.strip(&t.title).filter(|w| !w.is_empty());
        // A page that only names its service needs no second line: the ring tells how far it is.
        (work.unwrap_or(s.name).into(), work.map_or(String::new(), |_| s.name.into()))
    }
    /// How many notifications the apps have left, by app.
    pub fn unread_by_app(&self) -> HashMap<String, usize> {
        let mut all = HashMap::new();
        for n in self.notes.iter().filter(|_| self.cfg.home.notifications && self.cfg.bar.dynamic_island) {
            *all.entry(self.sender(n)).or_default() += 1;
        }
        all
    }
    /// What a player is called.
    pub fn player_name(&self, app: &str) -> String {
        let windows = self.wins.iter().filter_map(|w| Some((self.owner.get(&w.hwnd)?.as_str(), w.aumid.as_str(), w.exe.as_str())));
        self.app_name(smooth_core::tasks::media_owner(app, windows).unwrap_or(app))
    }
    /// The windows of Discord, front to back.
    pub fn discord(&self) -> Vec<isize> {
        self.wins.iter().filter(|w| os::discord::is_client(&w.exe)).map(|w| w.hwnd).collect()
    }
    /// Those of an app on a screen that are Discord's own.
    pub fn discord_on(&self, id: &str, monitor: isize) -> Vec<isize> {
        self.windows_on(id, monitor).iter().filter(|w| os::discord::is_client(&w.exe)).map(|w| w.hwnd).collect()
    }
    /// Short-lived overlays always have priority. Edge sampling only needs
    /// this check, without scanning the agenda and agents every time.
    fn transient_pill(&self) -> Option<Pill> {
        let now = Instant::now();
        let toast = self.toast.as_ref().map(|t| t.until).filter(|t| *t > now);
        let shot = self.shot.map(|s| s.until).filter(|t| *t > now);
        if let Some((what, _)) = self.level.filter(|l| l.1 > now && !self.level_in) {
            Some(Pill::Level(what))
        } else if shot.is_some() && shot > toast {
            // Of these two whichever came last.
            Some(Pill::Shot)
        } else if toast.is_some() {
            Some(Pill::Toast)
        } else if self.code.as_ref().is_some_and(|c| c.until > now) {
            Some(Pill::Code)
        } else {
            None
        }
    }
    /// A level that is changed while the pointer is on the open song shows there, in place of the line of
    /// the song: the island does not shrink away from under the wheel.
    pub fn level_inside(&self) -> Option<Level> {
        let now = Instant::now();
        self.level.filter(|l| l.1 > now && self.level_in && self.song_open(now)).map(|l| l.0)
    }
    /// A level has changed. It stays where it shows already, so that nothing swaps under the pointer; one
    /// that was in the song goes with it when the pointer leaves.
    pub fn show_level(&mut self, what: Level, time: Duration) {
        let now = Instant::now();
        let alone = self.level.is_some_and(|l| l.1 > now) && !self.level_in;
        self.level_in = !alone && self.song_open(now);
        self.level = Some((what, now + time));
    }
    /// Whether the song is what the pointer is on, with nothing in front of it but perhaps a level.
    fn song_open(&self, now: Instant) -> bool {
        let over = |t: Option<Instant>| t.is_none_or(|t| t <= now);
        let quiet = over(self.toast.as_ref().map(|t| t.until)) && over(self.shot.map(|s| s.until)) && over(self.code.as_ref().map(|c| c.until));
        let song = self.track.as_ref().is_some_and(|t| t.duration > 0.0) && self.lasting_pill() == Pill::Media;
        // Pointed at is not open yet: over tabs the island may be a sliver without its transients.
        let open = self.pointed.is_some_and(|m| self.islands.get(&m).is_none_or(|c| c.peek || c.mode == IslandMode::Full));
        self.cfg.bar.dynamic_island && open && quiet && song
    }
    /// Keeps what the pointer rests on, or has just left, from ending under it. Only what ended a moment ago
    /// is brought back: an old level must not show again.
    pub fn hold_transients(&mut self, now: Instant, held: bool) {
        let (since, left) = (self.pointed_since, self.pointed_left);
        let hold = |t: Instant| if t + HOLD > now { hold_until(t, since, left, held, now) } else { t };
        // Over a song the level gives its line back soon, also to a pointer that stays.
        let inside = !held && self.level_in;
        if let Some((_, t)) = self.level.as_mut().filter(|_| !inside) {
            *t = hold(*t);
        }
        if let Some(t) = self.toast.as_mut() {
            t.until = hold(t.until);
        }
        if let Some(c) = self.code.as_mut() {
            c.until = hold(c.until);
        }
        if let Some(s) = self.shot.as_mut() {
            s.until = hold(s.until);
        }
        if let Some(t) = self.track_until.as_mut() {
            *t = hold(*t);
        }
    }
    /// Notes when the pill changed what it shows.
    pub fn note_pill(&mut self, now: Instant) {
        let pill = self.pill();
        if self.pill_seen.as_ref().map(|s| &s.0) != Some(&pill) {
            // The first look after a while tells nothing about when it changed.
            let since = if self.pill_seen.is_some() { Some(now) } else { now.checked_sub(SETTLE) };
            self.pill_seen = since.map(|t| (pill, t));
        }
    }
    /// Whether the pill has only just changed what it shows. A press then is not for the new content,
    /// but a press on what was there before the change is not affected, as nothing changed.
    pub fn pill_settling(&self, now: Instant) -> bool {
        self.pill_seen.as_ref().is_some_and(|(_, at)| now.duration_since(*at) < SETTLE)
    }
    /// How bright a screen is, and whether that can be changed there.
    pub fn light_on(&self, monitor: isize) -> (f32, bool) {
        self.screens.iter().find(|s| s.monitor == monitor).map_or((self.light, false), |s| (s.level, true))
    }
    pub fn pill(&self) -> Pill {
        self.transient_pill().unwrap_or_else(|| self.lasting_pill())
    }
    /// What it shows when nothing has just happened.
    fn lasting_pill(&self) -> Pill {
        if self.timer.is_some() {
            Pill::Timer
        } else if self.track.as_ref().is_some_and(|t| t.playing) {
            Pill::Media
        } else if let Some((start, title)) = self.next_event() {
            Pill::Next(start, title.into())
        } else if !self.busy_agents().is_empty() {
            Pill::Agents
        } else if self.track.is_some() {
            Pill::Media
        } else {
            Pill::Idle
        }
    }
    /// The program of a service with limits. The one of Codex goes by the name ChatGPT.
    pub fn maker_app(&self, maker: &str) -> Option<&os::apps::App> {
        let find = |f: &dyn Fn(&os::apps::App) -> bool| self.apps.iter().find(|a| f(a));
        find(&|a| a.name.eq_ignore_ascii_case(maker)).or_else(|| find(&|a| a.name.starts_with(maker))).or_else(|| find(&|a| maker == "Codex" && a.id.starts_with("OpenAI.Codex_")))
    }
    /// T3 Code, if it is installed.
    pub fn t3(&self) -> Option<&os::apps::App> {
        self.apps.iter().find(|a| a.name.starts_with("T3 Code"))
    }
    /// The agents that wait for the user, or else those at work, if that is of interest.
    pub fn busy_agents(&self) -> Vec<&Agent> {
        let all = || self.agents.iter().flatten();
        let waiting: Vec<_> = all().filter(|a| a.phase.waits()).collect();
        if waiting.is_empty() && self.cfg.alerts.agents == Agents::All {
            all().filter(|a| a.phase == Phase::Working).collect()
        } else {
            waiting
        }
    }
    /// Does a program want the user?
    pub fn alert(&self, t: &Task) -> bool {
        t.windows.iter().any(|w| self.attention.contains(w)) || !t.windows.is_empty() && self.t3().is_some_and(|a| a.id == t.id) && self.agents.iter().flatten().any(|a| a.phase.waits())
    }
    /// The first event starting within the hour, own ones included.
    fn next_event(&self) -> Option<(i64, &str)> {
        let events = self.events.iter().filter(|e| !e.all_day).map(|e| (e.start, e.title.as_str()));
        // Without a time they are kept at midnight.
        let own = self.own.iter().filter(|e| minutes(e.start) != 0).map(|e| (e.start, e.title.as_str()));
        events.chain(own).filter(|e| (self.now - 300..=self.now + 3600).contains(&e.0)).min_by_key(|e| e.0)
    }
    /// Events of one day, own ones included, in order: start, end, title, place, index of an own event.
    pub fn agenda(&self, day: Date) -> Vec<(i64, i64, String, String, Option<usize>)> {
        let (a, b) = (day.at(0), day.add(1).at(0));
        let mut v: Vec<_> = self
            .events
            .iter()
            .filter(|e| e.start < b && e.end.max(e.start + 1) > a)
            .map(|e| (if e.all_day { a } else { e.start }, if e.all_day { b } else { e.end }, e.title.clone(), e.place.clone(), None))
            .collect();
        v.extend(self.own.iter().enumerate().filter(|(_, e)| e.start >= a && e.start < b).map(|(i, e)| (e.start, e.start, e.title.clone(), String::new(), Some(i))));
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.2.cmp(&b.2)));
        v
    }
    /// Let the pill say it, after what it is saying already.
    pub fn tell(&mut self, n: os::notify::Note, time: Duration) {
        const MOST: usize = 6;
        let now = Instant::now();
        let Some(t) = self.toast.as_mut().filter(|t| t.until > now) else {
            self.toast = Some(Toast::new(n, time));
            return;
        };
        if t.same(&n) {
            return t.follow(n);
        }
        t.until = t.until.min(now + Toast::SHORT);
        match self.waiting.iter_mut().find(|t| t.same(&n)) {
            Some(t) => t.follow(n),
            None => self.waiting.push_back(Toast::new(n, time)),
        }
        // The rest is in the home panel.
        while self.waiting.len() > MOST {
            self.waiting.pop_front();
        }
    }
    /// What the pill says is over: whoever waits is next.
    pub fn next_toast(&mut self) {
        self.toast = self.waiting.pop_front();
        let more = !self.waiting.is_empty();
        if let Some(t) = &mut self.toast {
            t.until = Instant::now() + if more { t.time.min(Toast::SHORT) } else { t.time };
        }
    }
    /// What tells senders apart. A program can go by several ids, but has one name.
    fn note_from(&self, n: &os::notify::Note) -> String {
        if n.app.trim().is_empty() {
            self.sender(n)
        } else {
            n.app.trim().to_lowercase()
        }
    }
    /// Notifications that need not be kept.
    pub fn stale_notes(&self, now: i64) -> Vec<u32> {
        let from: Vec<String> = self.notes.iter().map(|n| self.note_from(n)).collect();
        let items = self.notes.iter().zip(&from).map(|(n, from)| smooth_core::notes::Item { id: n.id, from, aumid: &n.aumid, title: &n.title, body: &n.body, at: n.at });
        smooth_core::notes::surplus(items.collect(), now, self.cfg.alerts.keep_hours)
    }
    /// The notifications by sender. Whoever wrote last is first.
    pub fn note_groups(&self) -> Vec<(String, Vec<&os::notify::Note>)> {
        let mut all: Vec<_> = self.notes.iter().collect();
        all.sort_by_key(|n| std::cmp::Reverse(n.at));
        let mut groups: Vec<(String, Vec<&os::notify::Note>)> = vec![];
        for n in all {
            let from = self.note_from(n);
            match groups.iter_mut().find(|g| g.0 == from) {
                Some(g) => g.1.push(n),
                None => groups.push((from, vec![n])),
            }
        }
        groups
    }
    pub fn unread(&self) -> usize {
        self.notes.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn note(id: u32, from: &str, title: &str, at: i64) -> os::notify::Note {
        os::notify::Note { id, app: from.into(), aumid: from.into(), title: title.into(), body: id.to_string(), at, face: None, link: None, rings: false }
    }
    fn state() -> State {
        State::new(Default::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None })
    }
    #[test]
    fn toasts_wait_for_their_turn() {
        let mut st = state();
        let time = Duration::from_secs(6);
        st.tell(note(1, "Chat", "Ola", 1), time);
        st.tell(note(2, "Mail", "Bank", 2), time);
        st.tell(note(3, "Chat", "Ola", 3), time);
        st.tell(note(4, "Mail", "Bank", 4), time);
        let t = st.toast.as_ref().unwrap();
        assert_eq!((t.note.id, &t.also[..], st.waiting.len()), (3, &[1][..], 1));
        st.next_toast();
        let t = st.toast.as_ref().unwrap();
        assert_eq!((t.note.id, &t.also[..]), (4, &[2][..]));
        assert!(t.until > Instant::now() + Duration::from_secs(5));
        st.next_toast();
        assert!(st.toast.is_none());
        for n in 0..20 {
            st.tell(note(n, &n.to_string(), "", 0), time);
        }
        assert_eq!(st.waiting.len(), 6);
    }
    #[test]
    fn notes_are_sorted_by_sender() {
        let mut st = state();
        st.notes = vec![note(1, "Mail", "a", 10), note(2, "Chat", "b", 20), note(3, "Mail", "c", 30)];
        let ids: Vec<Vec<u32>> = st.note_groups().iter().map(|g| g.1.iter().map(|n| n.id).collect()).collect();
        assert_eq!(ids, [vec![3, 1], vec![2]]);
    }
    #[test]
    fn a_second_screen_shows_what_is_on_it() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.main = 1;
        for (hwnd, id, monitor) in [(10, "a", 1), (11, "a", 2), (12, "b", 1)] {
            st.wins.push(os::wins::Win { hwnd, title: "x".into(), aumid: id.into(), exe: String::new(), pid: 1, minimized: false, monitor });
            st.owner.insert(hwnd, id.into());
        }
        let task = |id: &str, windows: &[isize], pinned| Task { id: id.into(), windows: windows.to_vec(), pinned };
        st.tasks = vec![task("pin", &[], true), task("a", &[10, 11], false), task("b", &[12], false)];
        let shown = |st: &State, m| st.tasks_on(m).iter().map(|t| format!("{}{}", t.id, t.windows.len())).collect::<Vec<_>>().join(" ");
        let windows = |st: &State, id, m| st.windows_on(id, m).iter().map(|w| w.hwnd).collect::<Vec<_>>();
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "pin0 a2 b1".into()));
        st.cfg.bar.apps_on = AppsOn::MainAndOwn;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a2 b1".into(), "a1".into()));
        assert_eq!((windows(&st, "a", 1), windows(&st, "a", 2)), (vec![10, 11], vec![11]));
        assert_eq!(windows(&st, "b", 2), [12], "better the one elsewhere than a second one");
        st.cfg.bar.apps_on = AppsOn::Own;
        assert_eq!((shown(&st, 1), shown(&st, 2)), ("pin0 a1 b1".into(), "a1".into()));
        // With a single bar nothing may go missing.
        st.cfg.bar.all_screens = false;
        assert_eq!(shown(&st, 1), "pin0 a2 b1");
    }
    #[test]
    fn a_holiday_lasts_all_day() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        st.events = vec![Event { title: "Holiday".into(), place: String::new(), start: d.at(0), end: d.add(2).at(0), all_day: true }];
        for day in [d, d.add(1)] {
            let v = st.agenda(day);
            assert_eq!((v.len(), v[0].0, v[0].1), (1, day.at(0), day.add(1).at(0)));
        }
        assert!(st.agenda(d.add(2)).is_empty());
    }
    #[test]
    fn what_else_plays_is_listed_and_can_go_on() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let player = |key, app: &str, title: &str, playing| os::media::Player {
            key,
            app: app.into(),
            title: title.into(),
            artist: String::new(),
            playing,
            can_play_pause: true,
            can_prev: false,
            can_next: false,
        };
        st.players = vec![player(1, "Spotify.exe", "Song", true), player(2, "Browser", "Video", true), player(3, "Chat", "", true), player(4, "Radio", "Talk", false)];
        let keys = |st: &State| st.others().iter().map(|p| p.key).collect::<Vec<_>>();
        assert!(keys(&st).is_empty(), "there is no song to put them next to");
        st.track = Some(os::media::Track {
            app: "spotify.exe".into(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: false,
            sources: 4,
        });
        assert_eq!(keys(&st), [2]);
        // Paused from the list: it stays, or it could not go on from there.
        st.players[1].playing = false;
        assert!(keys(&st).is_empty());
        st.held.push((2, Instant::now()));
        assert_eq!(keys(&st), [2]);
    }
    #[test]
    fn island_yields_immediately_and_waits_for_a_stable_gap() {
        let mut i = IslandContext::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        assert_eq!(i.adapt(IslandMode::Tucked, at), None);
        assert_eq!(i.adapt(IslandMode::Full, ms(10)), Some(ms(270)));
        assert_eq!(i.adapt(IslandMode::Full, ms(155)), Some(ms(270)));
        assert_eq!(i.adapt(IslandMode::Tucked, ms(160)), None);
        assert_eq!(i.adapt(IslandMode::Full, ms(190)), Some(ms(450)));
        assert_eq!(i.mode, IslandMode::Tucked);
        assert_eq!(i.adapt(IslandMode::Full, ms(450)), None);
        assert_eq!(i.mode, IslandMode::Full);
    }
    #[test]
    fn island_only_wakes_at_the_edge_and_keeps_controls_reachable() {
        let mut i = IslandContext { mode: IslandMode::Tucked, ..Default::default() };
        let tucked = smooth_core::rect(100.0, -6.0, 96.0, 16.0);
        assert!(i.contains(tucked, 140.0, 0.0));
        assert!(!i.contains(tucked, 140.0, 7.0));
        assert!(!i.contains(tucked, 140.0, -1.0));
        assert!(!i.contains(tucked, 200.0, 0.0));
        i.peek = true;
        let full = smooth_core::rect(10.0, 6.0, 276.0, 44.0);
        assert!(i.contains(full, 140.0, 0.0));
        assert!(i.contains(full, 260.0, 36.0));
        assert!(!i.contains(full, 260.0, 50.0));
    }
    #[test]
    fn island_ignores_a_sweep_and_tolerates_brief_exits() {
        let mut i = IslandContext::default();
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        assert!(!i.point(Some((20.0, 0.0)), at));
        assert!(!i.point(Some((36.0, 0.0)), ms(155)));
        assert!(i.point(Some((35.0, 1.0)), ms(320)));
        assert!(!i.point(None, ms(400)));
        assert!(!i.point(Some((110.0, 30.0)), ms(540)));
        assert!(!i.point(None, ms(600)));
        assert!(i.point(None, ms(800)));
        assert!(!i.peek);
    }
    #[test]
    fn dynamic_island_adapts_unless_peeked_or_urgent() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        st.cfg.bar.dynamic_island = true;
        st.cfg.bar.adaptive_island = true;
        st.islands.entry(1).or_default().mode = IslandMode::Tucked;
        st.islands.entry(2).or_default().mode = IslandMode::Compact;
        assert_eq!(st.island_visual(2), IslandMode::Compact);
        assert_eq!(st.island_visual(3), IslandMode::Full);
        assert_eq!(st.island_visual(1), IslandMode::Tucked);
        st.islands.get_mut(&1).unwrap().peek = true;
        assert_eq!(st.island_visual(1), IslandMode::Full);
        st.islands.get_mut(&1).unwrap().peek = false;
        st.level = Some((Level::Volume, Instant::now() + std::time::Duration::from_secs(5)));
        assert_eq!(st.island_visual(1), IslandMode::Full);
        st.level = None;
        st.track = Some(os::media::Track {
            app: "Player".into(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 9.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        });
        st.track_until = Some(Instant::now() + Duration::from_secs(5));
        assert_eq!((st.island_visual(1), st.island_visual(2)), (IslandMode::Tucked, IslandMode::Full));
        st.track_until = None;
        assert_eq!(st.island_visual(2), IslandMode::Compact);
        st.cfg.bar.adaptive_island = false;
        assert_eq!(st.island_visual(1), IslandMode::Full);
    }
    #[test]
    fn the_pill_shows_events_of_your_own() {
        let mut st = State::new(Config::default(), os::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None });
        let d = Date::new(2026, 12, 24);
        let own = |title: &str, start| OwnEvent { title: title.into(), start };
        st.now = d.at(14 * 60 + 30);
        st.own = vec![own("Later", d.at(16 * 60)), own("Dentist", d.at(15 * 60))];
        assert_eq!(st.pill(), Pill::Next(d.at(15 * 60), "Dentist".into()));
        st.events = vec![Event { title: "Call".into(), place: String::new(), start: d.at(14 * 60 + 45), end: d.at(15 * 60), all_day: false }];
        assert_eq!(st.pill(), Pill::Next(d.at(14 * 60 + 45), "Call".into()));
        // One without a time is kept at midnight, and does not start then.
        st.now = d.at(23 * 60 + 30);
        st.own = vec![own("Birthday", d.add(1).at(0))];
        assert_eq!(st.next_event(), None);
    }
    fn song() -> os::media::Track {
        os::media::Track {
            app: "Player".into(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: true,
            position: 0.0,
            duration: 9.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        }
    }
    #[test]
    fn a_pointer_resting_on_a_transient_holds_it_and_lets_go_in_time() {
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        // Resting on it, it lasts past its time.
        assert_eq!(hold_until(ms(500), Some(at), None, false, ms(900)), ms(2100));
        // Left at 900 ms, it stays 1.2 s more.
        assert_eq!(hold_until(ms(1000), None, Some(ms(900)), false, ms(950)), ms(2100));
        // Not pointed at, it ends when due.
        assert_eq!(hold_until(ms(500), None, None, false, ms(900)), ms(500));
        // A parked pointer lets go after the cap.
        let parked = at + HOLD_CAP + Duration::from_millis(1);
        assert_eq!(hold_until(ms(500), Some(at), None, false, parked), ms(500));
        // A slider held past the cap still holds.
        let dragged = at + HOLD_CAP + Duration::from_secs(5);
        assert_eq!(hold_until(ms(500), Some(at), None, true, dragged), dragged + HOLD);
    }
    #[test]
    fn hold_brings_back_only_what_ended_a_moment_ago() {
        let mut st = state();
        let now = Instant::now();
        st.pointed_since = Some(now - Duration::from_secs(1));
        st.level = Some((Level::Volume, now - Duration::from_millis(100)));
        st.hold_transients(now, false);
        assert!(st.level.is_some_and(|l| l.1 > now));
        st.level = Some((Level::Volume, now - Duration::from_secs(5)));
        st.hold_transients(now, false);
        assert!(st.level.is_some_and(|l| l.1 < now));
    }
    #[test]
    fn the_level_shows_inside_the_song_only_while_pointed_at() {
        let mut st = state();
        st.cfg.bar.dynamic_island = true;
        st.track = Some(song());
        let time = Duration::from_secs(2);
        st.show_level(Level::Brightness, time);
        assert_eq!((st.level_inside(), st.pill()), (None, Pill::Level(Level::Brightness)));
        // A pointer that comes to a level of its own finds it there, also when it goes on changing.
        st.pointed = Some(1);
        st.show_level(Level::Brightness, time);
        assert_eq!((st.level_inside(), st.pill()), (None, Pill::Level(Level::Brightness)));
        // Over tabs it is not open just because the pointer is on it.
        st.level = None;
        st.islands.insert(1, IslandContext { mode: IslandMode::Tucked, ..Default::default() });
        st.show_level(Level::Brightness, time);
        assert_eq!(st.pill(), Pill::Level(Level::Brightness));
        st.level = None;
        st.islands.get_mut(&1).unwrap().peek = true;
        st.show_level(Level::Brightness, time);
        assert_eq!(st.pill(), Pill::Media);
        assert_eq!(st.level_inside(), Some(Level::Brightness));
        // It gives the line of the song back in its own time, unless the slider is held.
        let now = Instant::now();
        (st.pointed_since, st.level) = (Some(now), Some((Level::Brightness, now)));
        st.hold_transients(now, false);
        assert_eq!(st.level, Some((Level::Brightness, now)));
        st.hold_transients(now, true);
        assert_eq!(st.level_inside(), Some(Level::Brightness));
        st.toast = Some(Toast::new(note(1, "Chat", "Ola", 1), Duration::from_secs(5)));
        assert_eq!(st.level_inside(), None);
        st.toast = None;
        st.timer = None;
        st.cfg.bar.dynamic_island = false;
        assert_eq!(st.level_inside(), None);
    }
    #[test]
    fn brightness_reads_the_screen_it_is_set_for() {
        let mut st = state();
        st.light = 0.7;
        st.screens = vec![os::power::Screen { monitor: 1, level: 0.3 }];
        assert_eq!(st.light_on(1), (0.3, true));
        assert_eq!(st.light_on(2), (0.7, false));
    }
    #[test]
    fn a_press_right_after_the_pill_changed_is_not_for_the_new_content() {
        let mut st = state();
        let now = Instant::now();
        st.pill_seen = Some((Pill::Toast, now));
        assert!(st.pill_settling(now + Duration::from_millis(100)));
        assert!(!st.pill_settling(now + SETTLE));
        st.pill_seen = None;
        assert!(!st.pill_settling(now));
    }
    #[test]
    fn a_mode_that_comes_under_a_pointer_waits_until_it_leaves() {
        let mut i = IslandContext { mode: IslandMode::Tucked, ..Default::default() };
        let at = Instant::now();
        let ms = |n| at + Duration::from_millis(n);
        assert!(!i.point(Some((140.0, 0.0)), at));
        assert!(i.point(Some((140.0, 0.0)), ms(200)));
        assert_eq!(i.adapt(IslandMode::Compact, ms(300)), None);
        assert_eq!(i.mode, IslandMode::Tucked);
        assert!(!i.point(None, ms(400)));
        assert!(i.point(None, ms(600)));
        assert_eq!(i.mode, IslandMode::Compact);
        assert!(!i.peek);
    }
}
