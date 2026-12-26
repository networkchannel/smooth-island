//! Classify on the app worker while link arguments and package paths are available.
use super::{installed, item, known_dir, prop, steam, App};
use smooth_core::search::fold;
use std::collections::HashSet;
use std::path::Path;
use windows::core::Interface;
use windows::Win32::Storage::EnhancedStorage::{PKEY_Link_Arguments, PKEY_Link_TargetParsingPath};
use windows::Win32::UI::Shell::{FOLDERID_CommonPrograms, FOLDERID_Desktop, FOLDERID_Programs, FOLDERID_PublicDesktop, IShellItem2};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Game,
    #[default]
    App,
    Shortcut,
    Tool,
    Other,
}

fn path(s: &str) -> String {
    s.trim().trim_matches('"').replace('/', "\\").to_lowercase()
}

fn game_link(s: &str) -> bool {
    ["steam://rungameid/", "steam://run/", "com.epicgames.launcher://apps/", "uplay://launch/", "origin2://game/launch", "goggalaxy://launch/", "battlenet://launch/"]
        .iter()
        .any(|prefix| s.starts_with(prefix))
}

fn launcher(exe: &str) -> bool {
    matches!(exe, "steam.exe" | "epicgameslauncher.exe" | "galaxyclient.exe" | "riotclientservices.exe" | "battle.net.exe" | "eadesktop.exe" | "ubisoftconnect.exe")
}

pub(super) fn classify(a: &App, args: &str) -> Kind {
    let id = a.id.to_lowercase();
    let t = path(&a.target);
    let exe = t.rsplit('\\').next().unwrap_or_default();
    let args = args.trim().to_lowercase();
    if game_link(&id)
        || game_link(&a.target.to_lowercase())
        || game_link(args.trim_matches('"'))
        || matches!(exe, "steam.exe" | "riotclientservices.exe" | "galaxyclient.exe") && ["-applaunch ", "--launch-product=", "/command=rungame"].iter().any(|p| args.contains(p))
    {
        return Kind::Game;
    }
    let name = a.name.to_lowercase();
    if ["uninstall ", "désinstaller ", "odinstaluj ", "readme", "lisez-moi"].iter().any(|p| name.starts_with(p)) || matches!(exe, "unins000.exe" | "uninstall.exe" | "uninst.exe") {
        return Kind::Other;
    }
    if launcher(exe) {
        return Kind::App;
    }
    let place = path(&a.place);
    if ["\\steamapps\\common\\", "\\gog games\\", "\\xboxgames\\", "\\epic games\\", "\\ubisoft game launcher\\games\\", "\\ea games\\", "\\riot games\\"]
        .iter()
        .any(|p| (t.ends_with(".exe") && t.contains(p)) || place.contains(p))
        || id.starts_with("microsoft.microsoftsolitairecollection_")
        || id.starts_with("microsoft.minecraft")
    {
        return Kind::Game;
    }
    if [".msc", ".cpl"].iter().any(|x| t.ends_with(x) || args.ends_with(x))
        || matches!(exe, "mmc.exe" | "taskmgr.exe" | "regedit.exe" | "msinfo32.exe" | "control.exe" | "cleanmgr.exe" | "resmon.exe" | "msconfig.exe" | "odbcad32.exe" | "dfrgui.exe" | "eventvwr.exe")
        || ["microsoft.windowsterminal_", "microsoft.sechealthui_", "windows.immersivecontrolpanel_", "microsoft.windowsadministrativetools", "microsoft.windows.tools", "microsoft.windows.explorer"]
            .iter()
            .any(|p| id.starts_with(p))
    {
        return Kind::Tool;
    }
    if id.starts_with("http:")
        || id.starts_with("https:")
        || id.ends_with(".url")
        || a.target.contains("://")
        || [".url", ".lnk", ".bat", ".cmd", ".ps1", ".vbs", ".htm", ".html", ".pdf", ".chm", ".txt", ".rtf"].iter().any(|e| t.ends_with(e))
        || !args.is_empty()
            && (matches!(exe, "cmd.exe" | "powershell.exe" | "pwsh.exe" | "wscript.exe" | "cscript.exe" | "explorer.exe" | "rundll32.exe" | "wt.exe")
                || args.contains("https://")
                || args.contains("http://")
                || args.contains("--app-id="))
    {
        return Kind::Shortcut;
    }
    if matches!(exe, "cmd.exe" | "powershell.exe" | "pwsh.exe" | "wt.exe" | "regedt32.exe" | "explorer.exe" | "powershell_ise.exe" | "magnify.exe" | "mstsc.exe" | "osk.exe")
        || t.contains("\\windows\\system32\\")
        || t.contains("\\windows\\syswow64\\")
    {
        return Kind::Tool;
    }
    if !t.is_empty() && t.contains(":\\") && !t.ends_with(".exe") && !t.ends_with(".com") {
        return Kind::Shortcut;
    }
    Kind::App
}

struct GamePaths {
    custom: HashSet<String>,
    seen: HashSet<String>,
}
impl GamePaths {
    fn new(games: &[String], known: impl Iterator<Item = String>) -> Self {
        Self { custom: games.iter().map(|s| path(s)).collect(), seen: known.map(|s| path(&s)).collect() }
    }

    fn mark(&self, a: &mut App) {
        let t = path(if a.target.is_empty() { &a.id } else { &a.target });
        let exe = t.rsplit('\\').next().unwrap_or_default();
        if exe.ends_with(".exe") && (self.custom.contains(&t) || self.custom.contains(exe) || !launcher(exe) && self.seen.contains(&t)) {
            a.kind = Kind::Game;
        }
    }
}

// Read only local, small Internet shortcuts. Keep the file as the launch id,
// never save the URL or arguments in the catalog.
fn internet(file: &Path) -> Option<Kind> {
    let data = std::fs::read(file).ok()?;
    internet_kind(&data)
}

fn internet_kind(data: &[u8]) -> Option<Kind> {
    let text = if let Some(raw) = data.strip_prefix(&[0xff, 0xfe]) {
        String::from_utf16_lossy(&raw.as_chunks::<2>().0.iter().copied().map(u16::from_le_bytes).collect::<Vec<_>>())
    } else {
        String::from_utf8_lossy(data).into_owned()
    };
    let url = text.trim_start_matches('\u{feff}').lines().find_map(|s| s.trim().split_once('=').filter(|(k, _)| k.eq_ignore_ascii_case("url")))?.1.trim().to_lowercase();
    if game_link(&url) {
        Some(Kind::Game)
    } else if url.starts_with("https://") || url.starts_with("http://") {
        Some(Kind::Shortcut)
    } else {
        None
    }
}

fn links(dir: &Path, desktop: bool, depth: u8, apps: &mut Vec<App>, names: &mut HashSet<String>, games: &GamePaths) {
    use std::os::windows::fs::MetadataExt;
    use windows::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_REPARSE_POINT};
    for f in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let Ok(m) = f.metadata() else { continue };
        if m.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_REPARSE_POINT | FILE_ATTRIBUTE_OFFLINE).0 != 0 {
            continue;
        }
        let file = f.path();
        if m.is_dir() {
            if depth > 0 {
                links(&file, desktop, depth - 1, apps, names, games);
            }
            continue;
        }
        let Some(name) = file.file_stem().and_then(|n| n.to_str()) else { continue };
        let key = name.to_lowercase();
        if names.contains(&key) {
            continue;
        }
        let id = file.to_string_lossy().into_owned();
        let kind = match file.extension().and_then(|s| s.to_str()).unwrap_or_default().to_lowercase().as_str() {
            "url" if m.len() <= 65536 => internet(&file),
            "lnk" if desktop => {
                let Some(i) = item(&id).ok().and_then(|i| i.cast::<IShellItem2>().ok()) else { continue };
                let mut a = App { name: name.into(), target: prop(&i, &PKEY_Link_TargetParsingPath), ..Default::default() };
                games.mark(&mut a);
                Some(if a.kind == Kind::Game || classify(&a, &prop(&i, &PKEY_Link_Arguments)) == Kind::Game { Kind::Game } else { Kind::Shortcut })
            }
            _ => None,
        };
        if let Some(kind) = kind {
            names.insert(key);
            apps.push(App { id, name: name.into(), kind, ..Default::default() });
        }
    }
}

fn merge(apps: &mut Vec<App>, steam: Vec<App>) {
    let names: std::collections::HashMap<_, _> = apps.iter().enumerate().map(|(i, a)| (a.name.to_lowercase(), i)).collect();
    let ids: std::collections::HashMap<_, _> = apps.iter().enumerate().map(|(i, a)| (a.id.clone(), i)).collect();
    for g in steam {
        if let Some(&i) = ids.get(&g.id).or_else(|| names.get(&g.name.to_lowercase())) {
            apps[i].kind = Kind::Game;
        } else {
            apps.push(g);
        }
    }
}

pub fn catalog(games: &[String]) -> Vec<App> {
    let mut apps = installed();
    let games = GamePaths::new(games, crate::wins::game_paths());
    for a in &mut apps {
        games.mark(a);
    }
    merge(&mut apps, steam());
    let mut names = apps.iter().map(|a| a.name.to_lowercase()).collect();
    for (id, desktop) in [(&FOLDERID_Programs, false), (&FOLDERID_CommonPrograms, false), (&FOLDERID_Desktop, true), (&FOLDERID_PublicDesktop, true)] {
        if let Some(dir) = known_dir(id).filter(|p| p.to_string_lossy().get(1..3) == Some(":\\")) {
            links(&dir, desktop, if desktop { 0 } else { 5 }, &mut apps, &mut names, &games);
        }
    }
    apps.sort_by_cached_key(|a| a.name.chars().map(fold).collect::<String>());
    apps
}

#[cfg(test)]
mod tests {
    use super::*;
    fn app(target: &str) -> App {
        App { name: "Orbit".into(), target: target.into(), ..Default::default() }
    }

    #[test]
    fn launcher_and_game_are_distinct() {
        let steam = app(r"C:\Steam\Steam.exe");
        assert_eq!(classify(&steam, ""), Kind::App);
        assert_eq!(classify(&steam, "-applaunch 42"), Kind::Game);
        assert_eq!(classify(&app(r"D:\STEAMAPPS\common\Orbit\game.exe"), ""), Kind::Game);
        assert_eq!(classify(&app(r"D:\Epic Games\Launcher\EpicGamesLauncher.exe"), ""), Kind::App);
        assert_eq!(classify(&app(r"D:\Games\game_editor.exe"), ""), Kind::App);
    }

    #[test]
    fn commands_and_tools_use_the_original_target_and_arguments() {
        let cmd = app(r"C:\Windows\System32\cmd.exe");
        assert_eq!(classify(&cmd, ""), Kind::Tool);
        assert_eq!(classify(&cmd, "/k env.cmd"), Kind::Shortcut);
        assert_eq!(classify(&app("msedge.exe"), "--app-id=abc"), Kind::Shortcut);
        assert_eq!(classify(&app("https://example.org"), ""), Kind::Shortcut);
        assert_eq!(classify(&app("unins000.exe"), ""), Kind::Other);
        assert_eq!(classify(&app(""), ""), Kind::App);
    }

    #[test]
    fn game_rules_match_files_or_complete_paths_only() {
        let mut v = [app("C:/A/Orbit.EXE"), app("C:/A/MyOrbit.exe"), app("C:/A/Play.exe"), app("C:/B/play.exe"), app("D:/B/Race.exe")];
        let games = GamePaths::new(&["orbit.exe".into(), r"C:\B\play.exe".into()], [r"d:\b\race.exe".to_owned()].into_iter());
        for a in &mut v {
            games.mark(a);
        }
        assert_eq!(v.map(|a| a.kind), [Kind::Game, Kind::App, Kind::App, Kind::Game, Kind::Game]);
    }

    #[test]
    fn steam_keeps_the_windows_id_for_pins() {
        let mut apps = vec![App { id: "Windows.Orbit".into(), ..app("") }];
        merge(&mut apps, vec![App { name: "ORBIT".into(), id: "steam://rungameid/42".into(), ..app("") }]);
        assert_eq!(apps.len(), 1);
        assert_eq!(apps[0].kind, Kind::Game);
        assert_eq!(apps[0].id, "Windows.Orbit");
    }

    #[test]
    fn internet_shortcuts_only_accept_supported_schemes() {
        assert_eq!(internet_kind(b"[InternetShortcut]\r\nURL=steam://rungameid/42"), Some(Kind::Game));
        assert_eq!(internet_kind(b"URL=com.epicgames.launcher://apps/Orbit?action=launch"), Some(Kind::Game));
        assert_eq!(internet_kind(b"URL=https://example.org"), Some(Kind::Shortcut));
        assert_eq!(internet_kind(b"URL=file:///example.exe"), None);
        let utf16: Vec<_> = "\u{feff}URL=https://example.org".encode_utf16().flat_map(u16::to_le_bytes).collect();
        assert_eq!(internet_kind(&utf16), Some(Kind::Shortcut));
    }
}
