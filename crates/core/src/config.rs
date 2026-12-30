//! Settings. One TOML file; anything missing or wrong falls back to its default.
use crate::color::Color;
use crate::feeds::Town;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

macro_rules! choice {
    ($(#[$m:meta])* $n:ident { $($v:ident),+ }) => {
        $(#[$m])*
        #[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
        #[serde(rename_all = "kebab-case")]
        pub enum $n { #[default] $($v),+ }
        impl $n { pub const ALL: &'static [$n] = &[$($n::$v),+]; }
    };
}

choice!(Edge { Bottom, Top });
choice!(
    /// Which open apps the bar of a screen shows, when there is one on every screen. `MainAndOwn`: all of them on the
    /// main one, elsewhere those with a window there. `Own`: on each those with a window there; pins stay on the main one.
    AppsOn { Everywhere, MainAndOwn, Own }
);
choice!(
    /// When the bar leaves by itself.
    Hide { Never, Covered, Always }
);
choice!(
    /// Which limit of an account stands for all of them.
    Number { Fullest, Session, Week }
);
choice!(
    /// What the numbers and rings of the AI limits stand for.
    Count { Left, Used }
);
choice!(
    /// How much of the AI limits the bar shows: only rings, one inside the other, or also words.
    Detail { Rings, Numbers, Names }
);
choice!(
    /// Which news of the agents in T3 Code the pill tells: none, only when one cannot go on alone, or also when one is done.
    Agents { Off, Needed, All }
);
choice!(
    /// Where an AI account is shown.
    Seat { Bar, Panel, Hidden }
);
choice!(
    /// What the disk island tells: the space that is left, or how busy the drive is.
    DiskShows { Free, Activity }
);
choice!(
    /// `Liquid`: clear glass that bends what is behind its edges.
    Glass { Live, Liquid, Wallpaper, Solid }
);
choice!(
    /// What the title bars of other programs are made of. `Alt` is the darker Mica of windows with tabs.
    Material { Own, Mica, Alt, Acrylic }
);
choice!(
    /// How round the corners of other programs' windows are.
    Corners { Own, Square, Small, Round }
);
choice!(Theme { Dark, Light, Auto });
choice!(SparkleTheme { None, Obsidian, Lapis, Amethyst, Scarlet });

impl SparkleTheme {
    pub const PRESETS: &'static [SparkleTheme] = &[SparkleTheme::Obsidian, SparkleTheme::Lapis, SparkleTheme::Amethyst, SparkleTheme::Scarlet];

    pub fn to_color(self) -> Option<crate::sparkle::SparkleColor> {
        use crate::sparkle::SparkleColor;
        match self {
            SparkleTheme::None => None,
            SparkleTheme::Obsidian => Some(SparkleColor::Obsidian),
            SparkleTheme::Lapis => Some(SparkleColor::Lapis),
            SparkleTheme::Amethyst => Some(SparkleColor::Amethyst),
            SparkleTheme::Scarlet => Some(SparkleColor::Scarlet),
        }
    }

    pub fn from_color(c: crate::sparkle::SparkleColor) -> Self {
        use crate::sparkle::SparkleColor;
        match c {
            SparkleColor::Obsidian => SparkleTheme::Obsidian,
            SparkleColor::Lapis => SparkleTheme::Lapis,
            SparkleColor::Amethyst => SparkleTheme::Amethyst,
            SparkleColor::Scarlet => SparkleTheme::Scarlet,
        }
    }

    fn tokens(self) -> Option<crate::sparkle::SparkleTokens> {
        self.to_color().map(|c| c.tokens())
    }

    pub fn parse(s: &str) -> Option<Self> {
        match s.trim().to_ascii_lowercase().as_str() {
            "none" | "off" | "" => Some(SparkleTheme::None),
            "obsidian" => Some(SparkleTheme::Obsidian),
            "lapis" | "lapis-lazuli" => Some(SparkleTheme::Lapis),
            "amethyst" => Some(SparkleTheme::Amethyst),
            "scarlet" => Some(SparkleTheme::Scarlet),
            _ => None,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            SparkleTheme::None => "Off",
            SparkleTheme::Obsidian => "Obsidian",
            SparkleTheme::Lapis => "Lapis",
            SparkleTheme::Amethyst => "Amethyst",
            SparkleTheme::Scarlet => "Scarlet",
        }
    }

    pub fn swatch(self) -> Option<Color> {
        self.tokens().map(|t| t.swatch)
    }

    pub fn default_accent(self, mix: SparkleTheme) -> Option<Color> {
        let a = self.tokens()?;
        match mix.tokens().filter(|_| mix != self) {
            Some(b) => Some(a.accent.mix(b.accent, 0.5)),
            None => Some(a.accent),
        }
    }

    pub fn palette(self, accent_override: Option<Color>, strength: f32) -> Option<crate::color::Palette> {
        self.palette_with(SparkleTheme::None, accent_override, strength)
    }

    /// Build a single Sparkle palette or blend two Sparkle themes into a dual-tone gradient.
    pub fn palette_with(self, mix: SparkleTheme, accent_override: Option<Color>, strength: f32) -> Option<crate::color::Palette> {
        let first = self.to_color()?;
        let mut colors = vec![first];
        if let Some(second) = mix.to_color().filter(|&b| b != first) {
            colors.push(second);
        }
        let look = crate::sparkle::SparkleLook {
            colors,
            fade: true,
            animate_fade: false,
            directional: true,
            direction: 90,
            duration: 2.0,
            contours: true,
            animate_lines: true,
            cursor_react: true,
            tint_alpha: strength,
        };
        look.palette(accent_override, strength)
    }
}
choice!(MotionStyle { Springy, Calm });
choice!(MotionSpeed { Normal, Relaxed, Snappy });
choice!(Animations { On, Auto, Off });
choice!(Clock { Auto, H24, H12 });
choice!(Units { Celsius, Fahrenheit });
choice!(Size { Normal, Small, Large, Larger });
choice!(Engine { Google, DuckDuckGo, Bing, Brave });

impl Size {
    pub fn factor(self) -> f32 {
        match self {
            Size::Small => 0.88,
            Size::Normal => 1.0,
            Size::Large => 1.14,
            Size::Larger => 1.3,
        }
    }
}

impl Engine {
    pub fn url(self, q: &str) -> String {
        let base = match self {
            Engine::Google => "https://www.google.com/search?q=",
            Engine::DuckDuckGo => "https://duckduckgo.com/?q=",
            Engine::Bing => "https://www.bing.com/search?q=",
            Engine::Brave => "https://search.brave.com/search?q=",
        };
        format!("{base}{}", crate::search::encode(q))
    }
    pub fn name(self) -> &'static str {
        match self {
            Engine::Google => "Google",
            Engine::DuckDuckGo => "DuckDuckGo",
            Engine::Bing => "Bing",
            Engine::Brave => "Brave",
        }
    }
}

// How much of a good thing: the bar, the Dynamic Island, the swelling of the icons.
choice!(Amount { Normal, Small, Large });

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Island {
    Status,
    Pill,
    Apps,
    Memory,
    Cpu,
    Disk,
    Network,
    Ai,
    Github,
    ScreenTime,
    Wallpaper,
    Tray,
    /// Processor, graphics card and memory in one, and a disk only when it is nearly full.
    System,
    Gpu,
    ShowDesktop,
}

impl Island {
    pub const ALL: &'static [Island] = &[
        Island::Status,
        Island::Pill,
        Island::Apps,
        Island::System,
        Island::Memory,
        Island::Cpu,
        Island::Gpu,
        Island::Disk,
        Island::Network,
        Island::Ai,
        Island::Github,
        Island::ScreenTime,
        Island::Wallpaper,
        Island::Tray,
        Island::ShowDesktop,
    ];
    /// The pill and the apps are the bar itself; the rest can be switched off.
    pub fn fixed(self) -> bool {
        matches!(self, Island::Pill | Island::Apps | Island::Status)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub general: General,
    pub look: Look,
    pub bar: Bar,
    pub home: Home,
    pub weather: WeatherCfg,
    pub search: SearchCfg,
    pub alerts: Alerts,
    pub games: Games,
    pub frames: Frames,
    pub feeds: Feeds,
    pub ai: Ai,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    /// `auto`, or the code of one of the languages in `i18n`.
    pub language: String,
    pub name: String,
    pub size: Size,
    pub replace_taskbar: bool,
    pub persistence: bool,
    pub win_key: bool,
    pub alt_tab: bool,
    pub media_keys: bool,
    /// Win+V opens our list of copied things.
    pub clips_key: bool,
    /// Win+Alt+K, D, H and A mute the microphone, Discord and the app in front.
    pub call_keys: bool,
    pub clock: Clock,
    pub clock_seconds: bool,
    pub week_starts_monday: bool,
    pub welcomed: bool,
    /// Ask GitHub for new versions.
    pub updates: bool,
    /// Put them in place without being asked, at a calm moment.
    pub auto_update: bool,
    /// Which defaults this file was written with.
    pub edition: u32,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Look {
    pub theme: Theme,
    pub sparkle: SparkleTheme,
    /// Optional second Sparkle theme (kept in sync with `sparkle_colors` for compatibility).
    pub sparkle_mix: SparkleTheme,
    /// Selected Sparkle themes (0 = off, 1..=4 = active Sparkle palettes).
    pub sparkle_colors: Vec<SparkleTheme>,
    /// Enable multi-colour fade/gradient when 2+ Sparkle themes are selected.
    pub sparkle_fade: bool,
    /// Animate the multi-colour fade (`true`) or keep a fixed directional gradient (`false`).
    pub sparkle_animate_fade: bool,
    /// Directional wipe (`true`) or uniform crossfade (`false`) while animating the fade.
    pub sparkle_directional: bool,
    /// Fade/gradient angle in degrees (`0..=315` in `45°` steps).
    pub sparkle_direction: u16,
    /// Fade transition duration in seconds (`0.5..=6.0` in `0.5` steps).
    pub sparkle_duration: f32,
    /// Draw Sparkle's topographic contour lines on surfaces.
    pub sparkle_lines: bool,
    /// Continuously animate Sparkle's contour lines.
    pub sparkle_animate_lines: bool,
    /// Deform Sparkle's contour lines near the pointer and ripple on click.
    pub sparkle_cursor: bool,
    pub glass: Glass,
    /// 0.3 (clear) – 0.95 (nearly solid).
    pub tint: f32,
    /// `#rrggbb`; empty follows the wallpaper.
    pub accent: String,
    pub font: String,
    pub slider_values: bool,
    pub style: MotionStyle,
    pub speed: MotionSpeed,
    pub animations: Animations,
    pub marquee: bool,
    pub album_colour: bool,
    pub animated_wallpaper: bool,
    /// The time and the day on the animated wallpaper.
    pub desktop_clock: bool,
}

impl Look {
    /// Active ordered list of unique Sparkle themes (empty when Sparkle is off).
    pub fn effective_sparkle_colors(&self) -> Vec<SparkleTheme> {
        let mut out = Vec::with_capacity(4);
        let src: &[SparkleTheme] = if !self.sparkle_colors.is_empty() {
            &self.sparkle_colors
        } else if self.sparkle != SparkleTheme::None {
            &[self.sparkle, self.sparkle_mix]
        } else {
            &[]
        };
        for &c in src {
            if c != SparkleTheme::None && !out.contains(&c) && out.len() < 4 {
                out.push(c);
            }
        }
        out
    }

    pub fn sparkle_active(&self) -> bool {
        !self.effective_sparkle_colors().is_empty()
    }

    pub fn set_sparkle_colors(&mut self, colors: Vec<SparkleTheme>) {
        let mut clean = Vec::with_capacity(4);
        for c in colors {
            if c != SparkleTheme::None && !clean.contains(&c) && clean.len() < 4 {
                clean.push(c);
            }
        }
        self.sparkle = clean.first().copied().unwrap_or(SparkleTheme::None);
        self.sparkle_mix = clean.get(1).copied().unwrap_or(SparkleTheme::None);
        self.sparkle_colors = clean;
    }

    /// Toggle a Sparkle colour on/off (matches SparkleClient's 1..=4 multi-select picker).
    pub fn toggle_sparkle_color(&mut self, color: SparkleTheme) {
        if color == SparkleTheme::None {
            self.clear_sparkle();
            return;
        }
        let mut list = self.effective_sparkle_colors();
        if let Some(pos) = list.iter().position(|&c| c == color) {
            list.remove(pos);
        } else if list.len() < 4 {
            list.push(color);
        }
        self.set_sparkle_colors(list);
    }

    pub fn clear_sparkle(&mut self) {
        self.sparkle = SparkleTheme::None;
        self.sparkle_mix = SparkleTheme::None;
        self.sparkle_colors.clear();
    }

    /// Toggle Sparkle fade; enabling with only one colour adds a second colour just like SparkleClient.
    pub fn set_sparkle_fade(&mut self, enabled: bool) {
        let mut list = self.effective_sparkle_colors();
        if enabled && list.len() == 1 {
            let second = if list[0] == SparkleTheme::Amethyst { SparkleTheme::Lapis } else { SparkleTheme::Amethyst };
            list.push(second);
            self.set_sparkle_colors(list);
        }
        self.sparkle_fade = enabled;
    }

    /// Build the runtime `SparkleLook` used by `Glass`, `App`, and `--render`.
    pub fn sparkle_look(&self, tint_alpha: f32, reduced_motion: bool) -> Option<crate::sparkle::SparkleLook> {
        let colors: Vec<_> = self.effective_sparkle_colors().into_iter().filter_map(SparkleTheme::to_color).collect();
        if colors.is_empty() {
            return None;
        }
        Some(crate::sparkle::SparkleLook {
            colors,
            fade: self.sparkle_fade,
            animate_fade: self.sparkle_animate_fade && !reduced_motion,
            directional: self.sparkle_directional,
            direction: ((self.sparkle_direction + 22) / 45 * 45) % 360,
            duration: ((self.sparkle_duration.clamp(0.5, 6.0) * 2.0).round() * 0.5).clamp(0.5, 6.0),
            contours: self.sparkle_lines,
            animate_lines: self.sparkle_animate_lines && !reduced_motion,
            cursor_react: self.sparkle_cursor && !reduced_motion,
            tint_alpha: tint_alpha.clamp(0.3, 0.95),
        })
    }

    pub fn sparkle_default_accent(&self) -> Option<Color> {
        self.sparkle_look(0.62, false)?.palette(None, 0.62).map(|p| p.accent)
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Bar {
    pub edge: Edge,
    pub dynamic_island: bool,
    pub adaptive_island: bool,
    pub island_size: Amount,
    /// The Dynamic Island takes on a shade of a dark window behind it.
    pub island_tone: bool,
    /// The Dynamic Island opens for a moment when a new song starts.
    pub island_songs: bool,
    /// The time, next to whatever the island shows.
    pub island_clock: bool,
    /// What is left of Claude Code, next to whatever the island shows.
    pub island_quota: bool,
    /// Height of the bar below the Dynamic Island.
    pub size: Amount,
    pub order: Vec<Island>,
    pub all_screens: bool,
    /// Only with a bar on every screen.
    pub apps_on: AppsOn,
    /// Open panels beside the bar without moving its islands.
    pub floating_panels: bool,
    pub hide: Hide,
    /// Only while the bar never hides.
    pub reserve_space: bool,
    /// App icon size in device-independent pixels.
    pub icon_size: f32,
    pub magnify: bool,
    pub magnify_by: Amount,
    /// Leave out what needs no attention, such as a full battery.
    pub tidy: bool,
    pub middle_click_closes: bool,
    pub labels: bool,
    pub disk: DiskShows,
    /// App ids. `None` until the first change: then the taskbar's own pins are used.
    pub pins: Option<Vec<String>>,
    pub hidden_apps: Vec<String>,
    /// Apps behind one button, made by hand or changed by hand.
    pub groups: Vec<crate::groups::Group>,
    /// Give the apps of each theme a group of their own.
    pub smart_groups: bool,
    /// Apps that were taken out of those.
    pub loose_apps: Vec<String>,
    pub icons: BTreeMap<String, String>,
    pub start_pins: Option<Vec<String>>,
    /// Persistent notification icon identities, in the order they were pinned.
    pub tray_pins: Vec<String>,
}

impl Bar {
    pub fn toggle_tray_pin(&mut self, key: &str) {
        if self.tray_pins.iter().any(|k| k == key) {
            self.tray_pins.retain(|k| k != key);
        } else {
            self.tray_pins.push(key.to_owned());
            if !self.order.contains(&Island::Tray) {
                let at = self.order.iter().position(|i| *i == Island::Status).unwrap_or(0);
                self.order.insert(at, Island::Tray);
            }
        }
    }
}

impl Bar {
    pub const ICON_SIZE_MIN: f32 = 16.0;
    pub const ICON_SIZE_MAX: f32 = 32.0;
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Home {
    pub media: bool,
    pub timer: bool,
    pub stash: bool,
    pub todo: bool,
    pub notifications: bool,
    pub calendar: bool,
    pub wheel_months: bool,
    pub focus_minutes: i64,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct WeatherCfg {
    pub town: Option<Town>,
    pub units: Units,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SearchCfg {
    pub engine: Engine,
    pub files: bool,
    pub recent: bool,
    /// Every app below the pins in Start; without it the search still finds them.
    pub all_apps: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Alerts {
    pub do_not_disturb: bool,
    pub in_pill: bool,
    /// Keep Windows from showing the same ones in a corner.
    pub hide_banners: bool,
    /// How many hours they stay in the list. 0 keeps all that Windows keeps.
    pub keep_hours: u32,
    /// Opening an app clears what it had to say.
    pub read_on_open: bool,
    pub codes: bool,
    /// Put a login code on the clipboard as soon as it comes.
    pub copy_codes: bool,
    pub seconds: u32,
    pub agents: Agents,
    /// Screenshots wait in the pill for a moment, to be dragged somewhere.
    pub shots: bool,
    pub muted: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Games {
    pub step_aside: bool,
    pub exes: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Feeds {
    pub github: String,
    pub calendars: Vec<String>,
    pub clipboard: bool,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Ai {
    /// Read what T3 Code knows.
    pub t3: bool,
    /// Read what the Claude app and Claude Code tell, and ask the Claude Code on this PC.
    pub claude: bool,
    pub codex: bool,
    pub antigravity: bool,
    /// Files and https addresses with numbers of one's own.
    pub sources: Vec<String>,
    pub number: Number,
    pub count: Count,
    pub detail: Detail,
    pub warn: bool,
    /// By account. For the others see `usage::seats`.
    pub accounts: BTreeMap<String, Seat>,
}

/// Which defaults a file was written with. Files of Smooth, and of the first smooth-island, do not say.
const EDITION: u32 = 1;

impl Default for General {
    fn default() -> Self {
        Self {
            language: crate::i18n::AUTO.into(),
            name: String::new(),
            size: Size::Normal,
            replace_taskbar: true,
            persistence: true,
            win_key: true,
            alt_tab: true,
            media_keys: true,
            clips_key: true,
            call_keys: true,
            clock: Clock::Auto,
            clock_seconds: false,
            week_starts_monday: true,
            welcomed: false,
            updates: true,
            auto_update: true,
            edition: EDITION,
        }
    }
}
impl Default for Look {
    fn default() -> Self {
        Self {
            theme: Theme::Auto,
            sparkle: SparkleTheme::None,
            sparkle_mix: SparkleTheme::None,
            sparkle_colors: vec![],
            sparkle_fade: true,
            sparkle_animate_fade: true,
            sparkle_directional: true,
            sparkle_direction: 90,
            sparkle_duration: 2.0,
            sparkle_lines: true,
            sparkle_animate_lines: true,
            sparkle_cursor: true,
            glass: Glass::Liquid,
            tint: 0.62,
            accent: String::new(),
            font: String::new(),
            slider_values: true,
            style: MotionStyle::Springy,
            speed: MotionSpeed::Normal,
            animations: Animations::On,
            marquee: true,
            album_colour: true,
            animated_wallpaper: false,
            desktop_clock: false,
        }
    }
}
impl Default for Bar {
    fn default() -> Self {
        use Island::*;
        Self {
            edge: Edge::Bottom,
            dynamic_island: true,
            adaptive_island: true,
            island_size: Amount::Normal,
            island_tone: true,
            island_songs: true,
            island_clock: true,
            island_quota: false,
            size: Amount::Normal,
            order: vec![System, Pill, Apps, Status, Ai],
            all_screens: true,
            apps_on: AppsOn::Everywhere,
            floating_panels: false,
            hide: Hide::Never,
            reserve_space: true,
            icon_size: 26.0,
            magnify: true,
            magnify_by: Amount::Normal,
            tidy: true,
            middle_click_closes: false,
            labels: true,
            disk: DiskShows::Free,
            pins: None,
            hidden_apps: vec![],
            groups: vec![],
            smart_groups: false,
            loose_apps: vec![],
            icons: BTreeMap::new(),
            start_pins: None,
            tray_pins: vec![],
        }
    }
}
impl Default for Home {
    fn default() -> Self {
        Self { media: true, timer: true, stash: true, todo: true, notifications: true, calendar: true, wheel_months: false, focus_minutes: 25 }
    }
}
impl Default for WeatherCfg {
    fn default() -> Self {
        Self { town: None, units: Units::Celsius }
    }
}
impl Default for SearchCfg {
    fn default() -> Self {
        Self { engine: Engine::Google, files: true, recent: true, all_apps: true }
    }
}
impl Default for Alerts {
    fn default() -> Self {
        Self {
            do_not_disturb: false,
            in_pill: true,
            hide_banners: true,
            keep_hours: 24,
            read_on_open: true,
            codes: true,
            copy_codes: false,
            seconds: 6,
            agents: Agents::Off,
            shots: true,
            muted: vec![],
        }
    }
}
/// The look of other programs' windows. By default nobody touches them.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Frames {
    pub material: Material,
    pub corners: Corners,
    /// Dark title bars also for programs that do not know about them, while programs are dark in Windows.
    pub dark: bool,
    /// The apps whose windows stay as they are.
    pub except: Vec<String>,
}
impl Frames {
    pub fn on(&self) -> bool {
        self.material != Material::Own || self.corners != Corners::Own || self.dark
    }
    pub fn toggle(&mut self, id: &str) {
        match self.except.iter().position(|x| x == id) {
            Some(i) => drop(self.except.remove(i)),
            None => self.except.push(id.into()),
        }
    }
}
impl Default for Games {
    fn default() -> Self {
        Self { step_aside: true, exes: vec![] }
    }
}
impl Default for Feeds {
    fn default() -> Self {
        Self { github: String::new(), calendars: vec![], clipboard: true }
    }
}

impl Default for Ai {
    fn default() -> Self {
        Self { t3: true, claude: true, codex: true, antigravity: true, sources: vec![], number: Number::Fullest, count: Count::Left, detail: Detail::Rings, warn: true, accounts: BTreeMap::new() }
    }
}
impl Ai {
    /// What to show for a limit of which this share, 0–1, is used.
    pub fn shown(&self, used: f32) -> f32 {
        match self.count {
            Count::Left => 1.0 - used,
            Count::Used => used,
        }
    }
}
impl Config {
    /// One bad value must not throw away the whole file, so each section is read on its own.
    pub fn parse(text: &str) -> Config {
        let Ok(t) = text.parse::<toml::Table>() else { return Config::default() };
        fn section<T: for<'a> Deserialize<'a> + Default + Serialize>(t: &toml::Table, k: &str) -> T {
            let Some(v) = t.get(k) else { return T::default() };
            if let Ok(x) = v.clone().try_into() {
                return x;
            }
            // Drop the keys that do not parse, keep the rest.
            let mut good = toml::Table::new();
            for (key, val) in v.as_table().into_iter().flatten() {
                let mut one = toml::Table::new();
                one.insert(key.clone(), val.clone());
                if toml::Value::Table(one).try_into::<T>().is_ok() {
                    good.insert(key.clone(), val.clone());
                }
            }
            toml::Value::Table(good).try_into().unwrap_or_default()
        }
        let mut c = Config {
            general: section(&t, "general"),
            look: section(&t, "look"),
            bar: section(&t, "bar"),
            home: section(&t, "home"),
            weather: section(&t, "weather"),
            search: section(&t, "search"),
            alerts: section(&t, "alerts"),
            games: section(&t, "games"),
            frames: section(&t, "frames"),
            feeds: section(&t, "feeds"),
            ai: section(&t, "ai"),
        };
        c.repair();
        c
    }
    /// Does anything need the notifications of other programs? If not, nobody reads them.
    pub fn reads_notifications(&self) -> bool {
        self.home.notifications || self.alerts.in_pill || self.alerts.codes
    }
    pub fn repair(&mut self) {
        // A language this version does not have, from a newer one or a typo, follows the system.
        if crate::i18n::find(&self.general.language).is_none() {
            self.general.language = crate::i18n::AUTO.into();
        }
        let mut seen = std::collections::HashSet::new();
        self.bar.order.retain(|i| seen.insert(*i));
        for (must, at) in [(Island::Pill, self.bar.order.len() / 2), (Island::Status, 0), (Island::Apps, usize::MAX)] {
            if !self.bar.order.contains(&must) {
                self.bar.order.insert(at.min(self.bar.order.len()), must);
            }
        }
        self.bar.repair_groups();
        self.look.tint = if self.look.tint.is_finite() { self.look.tint.clamp(0.3, 0.95) } else { 0.62 };
        let colors = self.look.effective_sparkle_colors();
        self.look.set_sparkle_colors(colors);
        self.look.sparkle_direction = ((self.look.sparkle_direction + 22) / 45 * 45) % 360;
        self.look.sparkle_duration = if self.look.sparkle_duration.is_finite() { ((self.look.sparkle_duration.clamp(0.5, 6.0) * 2.0).round() * 0.5).clamp(0.5, 6.0) } else { 2.0 };
        self.bar.icon_size = if self.bar.icon_size.is_finite() { self.bar.icon_size.clamp(Bar::ICON_SIZE_MIN, Bar::ICON_SIZE_MAX).round() } else { 26.0 };
        if !matches!(self.look.accent.as_str(), "" | "windows") && Color::parse(&self.look.accent).is_none() {
            self.look.accent.clear();
        }
        self.alerts.keep_hours = self.alerts.keep_hours.min(168);
        self.alerts.seconds = self.alerts.seconds.clamp(2, 60);
        self.home.focus_minutes = self.home.focus_minutes.clamp(1, 240);
    }
    /// A file from before smooth-island had defaults of its own: what was never changed in it becomes what is new.
    fn adopt(&mut self) {
        use Island::*;
        let new = Config::default();
        if self.bar.order == [Disk, Memory, Cpu, Status, Pill, Apps, Ai] {
            self.bar.order = new.bar.order;
        }
        if self.look.glass == Glass::Live {
            self.look.glass = new.look.glass;
        }
        self.look.desktop_clock = false;
        self.bar.dynamic_island = true;
        self.general.edition = EDITION;
    }
    pub fn load(path: &Path) -> Config {
        let Some(t) = crate::store::read(path) else { return Config::default() };
        let mut c = Config::parse(&t);
        match t.parse::<toml::Table>() {
            Ok(t) if t.get("general").and_then(|g| g.get("edition")).is_none() => c.adopt(),
            Ok(_) => {}
            // A slip made by hand would otherwise be lost for good with the next change.
            Err(_) => drop(std::fs::copy(path, path.with_extension("broken.toml"))),
        }
        c
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let text = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        crate::store::write_atomic(path, text.as_bytes())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn middle_click_keeps_the_old_default_and_remembers_the_choice() {
        let mut c = Config::parse("[bar]\nmagnify = false");
        assert!(!c.bar.middle_click_closes);
        c.bar.middle_click_closes = true;
        let saved = Config::parse(&toml::to_string_pretty(&c).unwrap());
        assert!(saved.bar.middle_click_closes);
        assert!(!saved.bar.magnify);
    }

    #[test]
    fn round_trip() {
        let mut c = Config::default();
        c.bar.icons.insert("app".into(), "C:\\x.png".into());
        c.weather.town = Some(Town { name: "Łódź".into(), region: "PL".into(), lat: 51.7, lon: 19.4 });
        c.bar.pins = Some(vec!["a".into()]);
        c.bar.toggle_smart_groups();
        c.bar.join("b", &crate::groups::Onto::App("a".into()), "Work");
        assert!(!Config::parse("[bar]\nall_screens = false").bar.floating_panels);
        c.bar.floating_panels = true;
        assert!(!c.bar.order.contains(&Island::ShowDesktop));
        c.bar.order.push(Island::ShowDesktop);
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
    }

    #[test]
    fn tray_pins_keep_their_order_and_their_place_on_the_bar() {
        let mut c = Config::parse("[bar]\norder = [\"status\", \"pill\", \"apps\"]");
        assert!(c.bar.tray_pins.is_empty() && !c.bar.order.contains(&Island::Tray));
        c.bar.toggle_tray_pin("app:chat:1");
        c.bar.toggle_tray_pin("guid:2222");
        assert_eq!(c.bar.tray_pins, ["app:chat:1", "guid:2222"]);
        assert!(c.bar.order.windows(2).any(|pair| pair == [Island::Tray, Island::Status]));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.tray_pins, ["guid:2222"]);
        c.bar.order.rotate_left(1);
        c.bar.toggle_tray_pin("guid:2222");
        c.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(c.bar.order.last(), Some(&Island::Tray));
        assert_eq!(c.bar.order.iter().filter(|i| **i == Island::Tray).count(), 1);
    }
    #[test]
    fn languages_round_trip() {
        for lang in ["auto", "en", "pl", "ru"] {
            let c = Config::parse(&format!("[general]\nlanguage = \"{lang}\"\n"));
            assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);
            assert_eq!(c.general.language, lang);
        }
        assert_eq!(Config::parse("[general]\nlanguage = \"unknown\"\n").general.language, "auto");
    }
    #[test]
    fn one_bad_value_costs_one_value() {
        let c = Config::parse("[look]\ntint = \"lots\"\nglass = \"solid\"\n[general]\nname = \"Ola\"\nsize = \"gigantic\"\n[bar]\norder = [\"cpu\", \"cpu\"]\n");
        assert_eq!((c.look.glass, c.look.tint, c.general.name.as_str(), c.general.size), (Glass::Solid, 0.62, "Ola", Size::Normal));
        for must in [Island::Pill, Island::Apps, Island::Status] {
            assert_eq!(c.bar.order.iter().filter(|i| **i == must).count(), 1);
        }
        assert_eq!(Config::parse("not toml ["), Config::default());
    }
    #[test]
    fn limits_count_down_unless_told_otherwise() {
        let ai = |s: &str| Config::parse(s).ai;
        assert_eq!((ai("").shown(0.25), ai("[ai]\ncount = \"used\"\n").shown(0.25)), (0.75, 0.25));
    }
    #[test]
    fn a_broken_file_is_kept() {
        let p = std::env::temp_dir().join(format!("smooth-{}.toml", std::process::id()));
        std::fs::write(&p, "[look\ntint = 0.5").unwrap();
        assert_eq!(Config::load(&p), Config::default());
        let copy = p.with_extension("broken.toml");
        assert_eq!(std::fs::read_to_string(&copy).unwrap(), "[look\ntint = 0.5");
        let _ = (std::fs::remove_file(p), std::fs::remove_file(copy));
    }
    #[test]
    fn files_of_smooth_get_the_look_of_this_one_once() {
        let p = std::env::temp_dir().join(format!("smooth-edition-{}.toml", std::process::id()));
        let load = |text: &str| {
            std::fs::write(&p, text).unwrap();
            Config::load(&p)
        };
        let old = "[look]\nglass = \"live\"\n[bar]\ndynamic_island = false\nicon_size = 30.0\norder = [\"disk\", \"memory\", \"cpu\", \"status\", \"pill\", \"apps\", \"ai\"]\n";
        let mut c = load(old);
        assert_eq!((c.look.glass, c.bar.dynamic_island, &c.bar.order, c.bar.icon_size), (Glass::Liquid, true, &Config::default().bar.order, 30.0));
        // An order somebody made stays, and so does glass that was picked.
        let own = load("[look]\nglass = \"solid\"\n[bar]\norder = [\"apps\", \"pill\", \"status\"]\n");
        assert_eq!((own.look.glass, &own.bar.order[..]), (Glass::Solid, &[Island::Apps, Island::Pill, Island::Status][..]));
        // Whoever goes back to the old look afterwards keeps it.
        c.bar.dynamic_island = false;
        c.look.glass = Glass::Live;
        let c = load(&toml::to_string_pretty(&c).unwrap());
        assert_eq!((c.bar.dynamic_island, c.look.glass), (false, Glass::Live));
        let _ = std::fs::remove_file(p);
    }
    #[test]
    fn values_are_clamped() {
        let c = Config::parse("[look]\ntint = 9.0\naccent = \"red\"\n[alerts]\nseconds = 0\n");
        assert_eq!((c.look.tint, c.look.accent.as_str(), c.alerts.seconds), (0.95, "", 2));
        assert_eq!(Config::parse("[look]\naccent = \"windows\"\n").look.accent, "windows");
    }
    #[test]
    fn persistence_defaults_on_and_can_be_disabled() {
        assert!(Config::default().general.persistence);
        assert!(Config::parse("").general.persistence);
        assert!(!Config::parse("[general]\npersistence = false\n").general.persistence);
    }
    #[test]
    fn sparkle_themes_and_blends_round_trip_and_stay_readable() {
        // Legacy sparkle + sparkle_mix migrates cleanly into sparkle_colors.
        let c = Config::parse("[look]\nsparkle = \"lapis\"\nsparkle_mix = \"amethyst\"\n");
        assert_eq!(c.look.effective_sparkle_colors(), vec![SparkleTheme::Lapis, SparkleTheme::Amethyst]);
        assert_eq!((c.look.sparkle, c.look.sparkle_mix), (SparkleTheme::Lapis, SparkleTheme::Amethyst));
        assert_eq!(Config::parse(&toml::to_string_pretty(&c).unwrap()), c);

        // Multi-select up to 4 colours, fade auto-adds a 2nd colour, direction/duration clamp properly.
        let mut multi = Config::default();
        multi.look.toggle_sparkle_color(SparkleTheme::Obsidian);
        assert_eq!(multi.look.effective_sparkle_colors(), vec![SparkleTheme::Obsidian]);
        multi.look.set_sparkle_fade(true);
        assert_eq!(multi.look.effective_sparkle_colors(), vec![SparkleTheme::Obsidian, SparkleTheme::Amethyst]);
        multi.look.toggle_sparkle_color(SparkleTheme::Lapis);
        multi.look.toggle_sparkle_color(SparkleTheme::Scarlet);
        assert_eq!(multi.look.effective_sparkle_colors().len(), 4);
        multi.look.sparkle_direction = 135;
        multi.look.sparkle_duration = 3.5;
        multi.look.sparkle_animate_fade = true;
        multi.look.sparkle_directional = true;
        multi.look.sparkle_lines = true;
        multi.look.sparkle_animate_lines = true;
        multi.look.sparkle_cursor = true;
        let round = Config::parse(&toml::to_string_pretty(&multi).unwrap());
        assert_eq!(round, multi);

        // Amethyst + enable fade picks Lapis as 2nd colour (matching SparkleClient).
        let mut am = Config::default();
        am.look.toggle_sparkle_color(SparkleTheme::Amethyst);
        am.look.set_sparkle_fade(true);
        assert_eq!(am.look.effective_sparkle_colors(), vec![SparkleTheme::Amethyst, SparkleTheme::Lapis]);

        // Clamping bad direction / duration values.
        let clamped = Config::parse("[look]\nsparkle_colors = [\"lapis\", \"lapis\", \"none\"]\nsparkle_direction = 400\nsparkle_duration = 12.0\n");
        assert_eq!(clamped.look.effective_sparkle_colors(), vec![SparkleTheme::Lapis]);
        assert_eq!(clamped.look.sparkle_direction, 45);
        assert_eq!(clamped.look.sparkle_duration, 6.0);

        assert!(SparkleTheme::None.palette_with(SparkleTheme::Lapis, None, 0.62).is_none());
        for &a in SparkleTheme::PRESETS {
            assert!(a.swatch().is_some());
            assert_eq!(SparkleTheme::parse(a.label()), Some(a));
            for &b in &[SparkleTheme::None, SparkleTheme::Obsidian, SparkleTheme::Lapis, SparkleTheme::Amethyst, SparkleTheme::Scarlet] {
                let p = a.palette_with(b, None, 0.34).expect("sparkle palette");
                assert!(p.capsule.is_some());
                assert!(p.text.contrast(p.solid) > 7.0, "{a:?}+{b:?}");
                assert!(p.on_accent.contrast(p.accent) > 3.0, "{a:?}+{b:?}");
                assert!(p.capsule.unwrap().contrast(Color::WHITE) > 12.0, "{a:?}+{b:?}");
            }
        }
    }
}
