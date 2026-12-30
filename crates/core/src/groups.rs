//! Groups of app buttons: made by hand, or by what the apps are for.
use crate::config::Bar;
use crate::tasks::Task;
use serde::{Deserialize, Serialize};

/// What an app is for. The place in `ALL` is part of the settings, so new ones go to the end.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Theme {
    Games,
    Chat,
    Media,
    Web,
    Ai,
    Code,
    Design,
    Office,
}
impl Theme {
    pub const ALL: [Theme; 8] = [Theme::Games, Theme::Chat, Theme::Media, Theme::Web, Theme::Ai, Theme::Code, Theme::Design, Theme::Office];

    /// The group that collects its apps.
    pub fn group(self) -> u32 {
        Theme::ALL.iter().position(|t| *t == self).unwrap_or(0) as u32 + 1
    }
    pub fn of_group(id: u32) -> Option<Theme> {
        Theme::ALL.get((id as usize).checked_sub(1)?).copied()
    }
    /// In English; the interface translates it.
    pub fn name(self) -> &'static str {
        match self {
            Theme::Games => "Games",
            Theme::Chat => "Messages",
            Theme::Media => "Music and video",
            Theme::Web => "Internet",
            Theme::Ai => "AI",
            Theme::Code => "Development",
            Theme::Design => "Creation",
            Theme::Office => "Office",
        }
    }
}

/// Words in the name or the id of an app that tell what it is for. The first theme that knows one has it, so the
/// special ones come before the general ones: ChatGPT is no messenger. `=` stands for the whole name, for words that
/// mean other things elsewhere.
const WORDS: &[(Theme, &[&str])] = &[
    (
        Theme::Ai,
        &[
            "claude",
            "anthropicclaude",
            "chatgpt",
            "openai",
            "codex",
            "gemini",
            "copilot",
            "perplexity",
            "opencode",
            "antigravity",
            "ollama",
            "lm studio",
            "lmstudio",
            "mistral",
            "deepseek",
            "grok",
            "=jan",
            "=poe",
            "comfyui",
        ],
    ),
    (
        Theme::Code,
        &[
            "visualstudio",
            "visualstudiocode",
            "visual studio",
            "vs code",
            "vscodium",
            "=cursor",
            "windsurf",
            "=zed",
            "sublime text",
            "notepad++",
            "jetbrains",
            "intellij",
            "pycharm",
            "webstorm",
            "phpstorm",
            "=rider",
            "clion",
            "goland",
            "rustrover",
            "datagrip",
            "android studio",
            "androidstudio",
            "windowsterminal",
            "=terminal",
            "powershell",
            "git",
            "github",
            "githubdesktop",
            "gitkraken",
            "sourcetree",
            "docker",
            "postman",
            "=insomnia",
            "=bruno",
            "filezilla",
            "winscp",
            "putty",
            "termius",
            "dbeaver",
            "heidisql",
            "wireshark",
            "http toolkit",
            "charles proxy",
            "neovim",
            "wezterm",
            "alacritty",
            "robloxstudio",
            "roblox studio",
            "unity",
            "unityhub",
            "unreal",
            "godot",
        ],
    ),
    (
        Theme::Chat,
        &[
            "discord",
            "whatsapp",
            "whatsappdesktop",
            "telegram",
            "=signal",
            "slack",
            "teams",
            "msteams",
            "zoom",
            "skype",
            "messenger",
            "outlook",
            "outlookforwindows",
            "thunderbird",
            "=element",
            "viber",
            "wechat",
            "=line",
            "guilded",
            "teamspeak",
            "mumble",
            "windowscommunicationsapps",
            "yourphone",
            "beeper",
            "webex",
        ],
    ),
    (
        Theme::Media,
        &[
            "spotify",
            "deezer",
            "tidal",
            "itunes",
            "applemusic",
            "apple music",
            "youtube",
            "netflix",
            "disney",
            "prime video",
            "primevideo",
            "amazonvideo",
            "crunchyroll",
            "twitch",
            "vlc",
            "videolan",
            "mpv",
            "plex",
            "jellyfin",
            "kodi",
            "zunemusic",
            "zunevideo",
            "foobar2000",
            "winamp",
            "aimp",
            "qobuz",
            "soundcloud",
            "stremio",
            "mpc-hc",
        ],
    ),
    (
        Theme::Games,
        &[
            "steam",
            "epicgameslauncher",
            "epic games",
            "riot",
            "riotclientservices",
            "valorant",
            "league of legends",
            "battle.net",
            "ubisoft",
            "=ea",
            "eadesktop",
            "gog",
            "galaxyclient",
            "minecraft",
            "roblox",
            "xboxapp",
            "gamingapp",
            "xbox",
            "rockstar",
            "playnite",
            "heroic",
            "bluestacks",
            "fortnite",
            "geforcenow",
            "geforce now",
            "=medal",
            "overwolf",
            "curseforge",
            "modrinth",
            "prismlauncher",
            "lunar client",
        ],
    ),
    (
        Theme::Design,
        &[
            "photoshop",
            "illustrator",
            "premiere",
            "aftereffects",
            "after effects",
            "lightroom",
            "indesign",
            "figma",
            "gimp",
            "inkscape",
            "krita",
            "blender",
            "davinci",
            "capcut",
            "clipchamp",
            "obs",
            "obsproject",
            "obs studio",
            "audacity",
            "ableton",
            "fl studio",
            "canva",
            "affinity",
            "mspaint",
            "paint",
            "photos",
            "shotcut",
            "kdenlive",
            "handbrake",
            "streamlabs",
            "reaper",
            "cinema 4d",
        ],
    ),
    (
        Theme::Office,
        &[
            "winword",
            "excel",
            "powerpnt",
            "powerpoint",
            "onenote",
            "msaccess",
            "=word",
            "=access",
            "notion",
            "obsidian",
            "libreoffice",
            "soffice",
            "onlyoffice",
            "evernote",
            "todoist",
            "todos",
            "ticktick",
            "acrobat",
            "acrord32",
            "sumatrapdf",
            "foxit",
            "trello",
            "asana",
            "clickup",
            "=linear",
            "whiteboard",
            "windowsnotepad",
            "=notepad",
            "stickynotes",
            "microsoftstickynotes",
        ],
    ),
];

/// What an app is for, if its name or its id tells.
pub fn theme(id: &str, name: &str) -> Option<Theme> {
    if id.starts_with("steam:") {
        return Some(Theme::Games);
    }
    let name = name.trim().to_lowercase();
    // Of a path only the program: its folders belong to whoever sorted them.
    let id = id.to_lowercase();
    let id = id.rsplit('\\').next().unwrap_or("").trim_end_matches(".exe").to_string();
    // `notepad++` and `battle.net` are looked for as they are, whole words only.
    let says = |text: &str, word: &str| {
        let part = |c: Option<char>| c.is_some_and(char::is_alphanumeric);
        text.match_indices(word).any(|(i, w)| !part(text[..i].chars().next_back()) && !part(text[i + w.len()..].chars().next()))
    };
    let known = |w: &&str| match w.strip_prefix('=') {
        Some(w) => name == w,
        None => says(&name, w) || says(&id, w),
    };
    WORDS.iter().find(|(_, words)| words.iter().any(&known)).map(|t| t.0).or_else(|| crate::service::browser(&id).then_some(Theme::Web))
}

/// Several apps behind one button.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Group {
    /// Up to `OWN` they belong to the themes.
    pub id: u32,
    /// Empty: what it is called by itself.
    pub name: String,
    pub apps: Vec<String>,
}
/// The first group made by hand.
const OWN: u32 = 100;

/// What an app is dropped on.
#[derive(Clone, Debug, PartialEq)]
pub enum Onto {
    App(String),
    Group(u32),
}

/// What stands on the bar: an app, or some of them behind one button.
#[derive(Clone, Debug, PartialEq)]
pub enum Entry {
    App(Task),
    Group(u32, Vec<Task>),
}
const PREFIX: &str = "group:";
impl Entry {
    /// Tells it apart from everything else on the bar.
    pub fn key(&self) -> String {
        match self {
            Entry::App(t) => t.id.clone(),
            Entry::Group(id, _) => key(*id),
        }
    }
    pub fn tasks(&self) -> &[Task] {
        match self {
            Entry::App(t) => std::slice::from_ref(t),
            Entry::Group(_, t) => t,
        }
    }
}
pub fn key(group: u32) -> String {
    format!("{PREFIX}{group}")
}
/// What a key stands for.
pub fn onto(key: &str) -> Onto {
    match key.strip_prefix(PREFIX).and_then(|n| n.parse().ok()) {
        Some(id) => Onto::Group(id),
        None => Onto::App(key.into()),
    }
}

/// The groups there are right now. `shown`: the apps on the bar and what they are for. One made by hand is there for
/// as long as any of its apps is; one for a theme needs two, or an app that was put into it, and the sorting by theme.
pub fn folders(bar: &Bar, shown: &[(String, Option<Theme>)]) -> Vec<Group> {
    let mut out: Vec<Group> = bar.groups.iter().filter(|g| g.id >= OWN || bar.smart_groups).cloned().collect();
    for g in &mut out {
        g.apps.retain(|a| shown.iter().any(|s| s.0 == *a));
    }
    if bar.smart_groups {
        let free: Vec<_> = shown.iter().filter(|s| !bar.loose_apps.contains(&s.0) && !bar.groups.iter().any(|g| g.apps.contains(&s.0))).collect();
        for t in Theme::ALL {
            let mut apps: Vec<String> = free.iter().filter(|s| s.1 == Some(t)).map(|s| s.0.clone()).collect();
            match out.iter_mut().find(|g| g.id == t.group()) {
                Some(g) if !g.apps.is_empty() || apps.len() > 1 => g.apps.append(&mut apps),
                None if apps.len() > 1 => out.push(Group { id: t.group(), name: String::new(), apps }),
                _ => {}
            }
        }
    }
    out.retain(|g| !g.apps.is_empty());
    out
}

/// Bring the apps of each group together, where the first of them is.
pub fn gather(order: &mut Vec<String>, folders: &[Group]) {
    for g in folders {
        let Some(at) = order.iter().position(|o| g.apps.contains(o)) else { continue };
        let (own, mut rest): (Vec<_>, Vec<_>) = std::mem::take(order).into_iter().partition(|o| g.apps.contains(o));
        rest.splice(at..at, own);
        *order = rest;
    }
}

/// What the bar shows for these apps, in their order.
pub fn entries(tasks: &[Task], folders: &[Group]) -> Vec<Entry> {
    let mut out: Vec<Entry> = vec![];
    for t in tasks {
        let Some(g) = folders.iter().find(|g| g.apps.contains(&t.id)) else {
            out.push(Entry::App(t.clone()));
            continue;
        };
        match out.iter_mut().find_map(|e| if let Entry::Group(id, list) = e { (*id == g.id).then_some(list) } else { None }) {
            Some(list) => list.push(t.clone()),
            None => out.push(Entry::Group(g.id, vec![t.clone()])),
        }
    }
    out
}

/// Move some apps before or after some others.
pub fn shift(order: &mut Vec<String>, block: &[String], target: &[String], after: bool) {
    let (own, mut rest): (Vec<_>, Vec<_>) = order.iter().cloned().partition(|o| block.contains(o));
    let mut there = rest.iter().enumerate().filter(|(_, o)| target.contains(o)).map(|(i, _)| i);
    let Some(at) = (if after { there.next_back().map(|i| i + 1) } else { there.next() }) else { return };
    rest.splice(at..at, own);
    *order = rest;
}

/// The thing under the middle of what is dragged, close enough to go into it rather than past it.
pub fn over(centres: &[f32], from: usize, x: f32, reach: f32) -> Option<usize> {
    centres.iter().enumerate().find(|(i, c)| *i != from && (x - **c).abs() <= reach).map(|(i, _)| i)
}

impl Bar {
    /// Put an app into a group, or make one of two apps. Returns the group.
    pub fn join(&mut self, app: &str, onto: &Onto, name: &str) -> u32 {
        for g in &mut self.groups {
            g.apps.retain(|a| a != app);
        }
        self.loose_apps.retain(|a| a != app);
        let (id, first) = match onto {
            Onto::Group(id) => (*id, None),
            Onto::App(other) => {
                self.loose_apps.retain(|a| a != other);
                (self.groups.iter().map(|g| g.id + 1).fold(OWN, u32::max), Some(other.clone()))
            }
        };
        if !self.groups.iter().any(|g| g.id == id) {
            self.groups.push(Group { id, name: name.into(), apps: vec![] });
        }
        if let Some(g) = self.groups.iter_mut().find(|g| g.id == id) {
            g.apps.extend(first);
            g.apps.push(app.into());
        }
        id
    }
    /// Take apps out of their groups, for good: the sorting by theme leaves them alone from now on.
    pub fn leave(&mut self, apps: &[String]) {
        for g in &mut self.groups {
            g.apps.retain(|a| !apps.contains(a));
        }
        if self.smart_groups {
            for a in apps {
                if !self.loose_apps.contains(a) {
                    self.loose_apps.push(a.clone());
                }
            }
        }
    }
    pub fn rename_group(&mut self, id: u32, name: &str) {
        match self.groups.iter_mut().find(|g| g.id == id) {
            Some(g) => g.name = name.into(),
            None => self.groups.push(Group { id, name: name.into(), apps: vec![] }),
        }
    }
    /// Sort the apps by theme, or stop. Starting again starts afresh.
    pub fn toggle_smart_groups(&mut self) {
        self.smart_groups ^= true;
        self.loose_apps.clear();
    }
    /// An app is in one group at most, and a group made by hand has at least two.
    pub(crate) fn repair_groups(&mut self) {
        let (mut ids, mut apps) = (std::collections::HashSet::new(), std::collections::HashSet::new());
        self.groups.retain(|g| (Theme::of_group(g.id).is_some() || g.id >= OWN) && ids.insert(g.id));
        for g in &mut self.groups {
            g.apps.retain(|a| apps.insert(a.clone()));
        }
        self.groups.retain(|g| if g.id >= OWN { g.apps.len() > 1 } else { !g.apps.is_empty() || !g.name.is_empty() });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ids(l: &[&str]) -> Vec<String> {
        l.iter().map(|s| s.to_string()).collect()
    }
    fn tasks(l: &[&str]) -> Vec<Task> {
        l.iter().map(|s| Task { id: s.to_string(), ..Default::default() }).collect()
    }
    fn shown(l: &[(&str, &str)]) -> Vec<(String, Option<Theme>)> {
        l.iter().map(|(id, name)| (id.to_string(), theme(id, name))).collect()
    }

    #[test]
    fn apps_are_known_by_what_they_are_for() {
        for (id, name, t) in [
            ("com.squirrel.AnthropicClaude.claude", "Claude", Some(Theme::Ai)),
            ("OpenAI.Codex_2p2nqsd0c76g0!App", "ChatGPT", Some(Theme::Ai)),
            ("ai.opencode.desktop", "OpenCode", Some(Theme::Ai)),
            ("electron.app.Antigravity", "Antigravity", Some(Theme::Ai)),
            ("com.squirrel.Discord.Discord", "Discord", Some(Theme::Chat)),
            ("MSTeams_8wekyb3d8bbwe!MSTeams", "Microsoft Teams", Some(Theme::Chat)),
            (r"C:\Users\a\AppData\Roaming\Spotify\Spotify.exe", "Spotify", Some(Theme::Media)),
            ("steam://rungameid/3199170", "BLOODSTRIKE", Some(Theme::Games)),
            (r"{7C5A40EF}\Steam\steam.exe", "Steam", Some(Theme::Games)),
            ("Brave", "Brave", Some(Theme::Web)),
            ("MSEdge", "Microsoft Edge", Some(Theme::Web)),
            ("Chrome", "Google Chrome", Some(Theme::Web)),
            ("Microsoft.VisualStudioCode", "Visual Studio Code", Some(Theme::Code)),
            (r"C:\Program Files\Notepad++\notepad++.exe", "Notepad++", Some(Theme::Code)),
            ("Microsoft.WindowsTerminal_8wekyb3d8bbwe!App", "Terminal", Some(Theme::Code)),
            ("Microsoft.Paint_8wekyb3d8bbwe!App", "Paint", Some(Theme::Design)),
            ("Microsoft.Office.WINWORD.EXE.15", "Word", Some(Theme::Office)),
            ("Microsoft.Windows.Explorer", "Explorer", None),
            ("Microsoft.WindowsCalculator_8wekyb3d8bbwe!App", "Calculator", None),
            ("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel", "Settings", None),
            // Words inside words, and folders, say nothing.
            (r"C:\Games\Steam\tool.exe", "Research Pad", None),
            ("Digital.Clock", "Teamster", None),
            ("Line6.Edit", "Line 6 HX Edit", None),
            ("todesktop.cursor", "Cursor", Some(Theme::Code)),
            ("LINE", "LINE", Some(Theme::Chat)),
        ] {
            assert_eq!(theme(id, name), t, "{name}");
        }
    }

    #[test]
    fn a_theme_needs_two_apps_and_leaves_alone_what_was_sorted_by_hand() {
        let apps = shown(&[("Brave", "Brave"), ("a.claude", "Claude"), ("b.chatgpt", "ChatGPT"), ("c.discord", "Discord")]);
        let mut bar = Bar::default();
        assert!(folders(&bar, &apps).is_empty());
        bar.toggle_smart_groups();
        assert_eq!(folders(&bar, &apps), [Group { id: Theme::Ai.group(), name: String::new(), apps: ids(&["a.claude", "b.chatgpt"]) }]);
        // What is taken out stays out, and one app alone is no group.
        bar.leave(&ids(&["a.claude"]));
        assert!(folders(&bar, &apps).is_empty());
        // Put into it by hand, anything holds it together.
        bar.join("Brave", &Onto::Group(Theme::Ai.group()), "");
        bar.repair_groups();
        assert_eq!(folders(&bar, &apps)[0].apps, ids(&["Brave", "b.chatgpt"]));
        // Without the sorting nothing is left of it. Starting again forgets what was taken out.
        bar.toggle_smart_groups();
        assert!(folders(&bar, &apps).is_empty());
        bar.toggle_smart_groups();
        assert_eq!(folders(&bar, &apps)[0].apps, ids(&["Brave", "a.claude", "b.chatgpt"]));
    }

    #[test]
    fn a_group_is_made_filled_named_and_dissolved() {
        let mut bar = Bar::default();
        let id = bar.join("b", &Onto::App("a".into()), "Work");
        assert_eq!(bar.join("c", &Onto::Group(id), "ignored"), id);
        assert_eq!(bar.groups, [Group { id, name: "Work".into(), apps: ids(&["a", "b", "c"]) }]);
        bar.rename_group(id, "Play");
        let other = bar.join("c", &Onto::App("d".into()), "");
        assert_ne!(other, id);
        assert_eq!((bar.groups[0].name.as_str(), &bar.groups[0].apps), ("Play", &ids(&["a", "b"])));
        bar.leave(&ids(&["a"]));
        bar.repair_groups();
        assert_eq!(bar.groups.iter().map(|g| g.id).collect::<Vec<_>>(), [other]);
        assert!(bar.loose_apps.is_empty());
    }

    #[test]
    fn a_name_for_a_theme_lasts_while_its_group_is_away() {
        let mut bar = Bar::default();
        bar.toggle_smart_groups();
        bar.rename_group(Theme::Games.group(), "Fun");
        bar.repair_groups();
        assert!(folders(&bar, &[]).is_empty());
        let apps = shown(&[("steam://rungameid/1", "One"), ("steam://rungameid/2", "Two")]);
        assert_eq!(folders(&bar, &apps)[0].name, "Fun");
    }

    #[test]
    fn groups_stand_where_their_first_app_does() {
        let g = [Group { id: 100, name: String::new(), apps: ids(&["d", "b"]) }];
        let mut order = ids(&["a", "b", "c", "d", "e"]);
        gather(&mut order, &g);
        assert_eq!(order, ids(&["a", "b", "d", "c", "e"]));
        let e = entries(&tasks(&["a", "b", "d", "c"]), &g);
        assert_eq!(e.iter().map(Entry::key).collect::<Vec<_>>(), ["a", "group:100", "c"]);
        assert_eq!(e[1].tasks().len(), 2);
        assert_eq!((onto("group:100"), onto("a")), (Onto::Group(100), Onto::App("a".into())));
        // As one they move past others.
        shift(&mut order, &ids(&["b", "d"]), &ids(&["e"]), true);
        assert_eq!(order, ids(&["a", "c", "e", "b", "d"]));
        shift(&mut order, &ids(&["e"]), &ids(&["a"]), false);
        assert_eq!(order, ids(&["e", "a", "c", "b", "d"]));
        shift(&mut order, &ids(&["e"]), &ids(&["gone"]), true);
        assert_eq!(order, ids(&["e", "a", "c", "b", "d"]));
    }

    #[test]
    fn the_middle_of_an_icon_takes_what_is_dropped() {
        let c = [24.0, 72.0, 120.0];
        assert_eq!(over(&c, 0, 62.0, 12.0), Some(1));
        assert_eq!(over(&c, 0, 48.0, 12.0), None);
        assert_eq!(over(&c, 1, 72.0, 12.0), None);
    }

    #[test]
    fn broken_groups_are_mended() {
        let group = |id, apps: &[&str]| Group { id, name: String::new(), apps: ids(apps) };
        let mut bar = Bar { groups: vec![group(0, &["x", "y"]), group(100, &["a", "b", "a"]), group(100, &["c", "d"]), group(101, &["b", "e"]), group(50, &["f", "g"])], ..Default::default() };
        bar.repair_groups();
        assert_eq!(bar.groups, [group(100, &["a", "b"])]);
    }
}
