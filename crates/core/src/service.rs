//! Which service a browser plays: Windows only hears of the browser, which has nothing to say but its own
//! logo. The marks are from Simple Icons (CC0) or plain letters; the names belong to their owners.

/// A service, and how it looks on a tile. Colours are `0xrrggbb`, the mark is an SVG path in a square of 24.
#[derive(Debug, PartialEq)]
pub struct Service {
    pub name: &'static str,
    /// What its pages call it.
    says: &'static [&'static str],
    pub tile: (u32, u32),
    pub ink: u32,
    /// Its colour where the ground is black.
    pub tint: u32,
    pub path: &'static str,
    /// Letters in place of a mark, or with it.
    pub word: &'static str,
    /// How much of the tile the mark takes.
    pub size: f32,
}

const BROWSERS: &[&str] = &["brave", "chrome", "edge", "firefox", "opera", "vivaldi", "arc", "zen", "librewolf", "waterfox", "chromium", "308046b0af4a39cb"];
/// Between the name of a page and that of its site.
const BETWEEN: &[&str] = &[" | ", " - ", " \u{2013} ", " \u{2014} ", " \u{b7} ", ": "];

/// Whether a player is a browser. `app`: its id or the name of its program.
pub fn browser(app: &str) -> bool {
    let app = app.to_lowercase();
    // Not for what merely has such letters in it: `Search` is not Arc.
    app.split(|c: char| !c.is_alphanumeric()).any(|w| BROWSERS.iter().any(|b| w == *b || b.len() > 4 && w.contains(b) || *b == "edge" && w == "msedge"))
}

impl Service {
    fn is(&self, s: &str) -> bool {
        let s = s.trim().to_lowercase();
        self.says.iter().any(|n| {
            let n = n.to_lowercase();
            // `Watch on Crunchyroll`, and Edge counts its other tabs: `YouTube and 3 more pages`.
            let more = s.strip_prefix(&n).is_some_and(|r| (r.starts_with(" and ") || r.starts_with(" et ")) && r.contains(|c: char| c.is_ascii_digit()));
            s == n || more || [" on ", " sur "].iter().any(|w| s.strip_suffix(&n).is_some_and(|r| r.ends_with(w)))
        })
    }
    /// What is left of the title of a page without the name of the service; None if it does not say it.
    pub fn strip<'a>(&self, page: &'a str) -> Option<&'a str> {
        let page = page.trim();
        if self.is(page) {
            return Some("");
        }
        let ends = BETWEEN[..5].iter().filter_map(|b| page.rsplit_once(b)).find(|(_, s)| self.is(s)).map(|p| p.0);
        ends.or_else(|| BETWEEN.iter().filter_map(|b| page.split_once(b)).find(|(s, _)| self.is(s)).map(|p| p.1)).map(str::trim)
    }
    /// It names itself last, as sites do.
    fn signs(&self, page: &str) -> bool {
        self.is(page) || BETWEEN[..5].iter().filter_map(|b| page.rsplit_once(b)).any(|(_, s)| self.is(s))
    }
}

/// The service behind what a browser plays. `windows`: the titles of its windows.
pub fn of<'a>(app: &str, title: &str, artist: &str, windows: impl Iterator<Item = &'a str>) -> Option<&'static Service> {
    if !browser(app) || title.trim().is_empty() {
        return None;
    }
    // Without an artist the title is the one of the page. With one it is the work's own, whatever it says.
    // The site signs at the end, whatever the work is called.
    let page = artist.trim().is_empty().then_some(title);
    let own = page.and_then(|p| ALL.iter().find(|s| s.signs(p)).or_else(|| ALL.iter().find(|s| s.strip(p).is_some())));
    own.or_else(|| {
        windows.filter(|w| w.contains(title.trim())).find_map(|w| {
            // The browser comes last, and with some of them the profile before it.
            let mut page = w;
            for _ in 0..3 {
                if let Some(s) = ALL.iter().find(|s| s.signs(page)) {
                    return Some(s);
                }
                page = BETWEEN[..5].iter().filter_map(|b| page.rfind(b)).max().map(|i| &page[..i])?;
            }
            None
        })
    })
}

pub static ALL: &[Service] = &[
    Service { name: "Netflix", says: &["Netflix"], tile: (0x1b1b1f, 0x000000), ink: 0xe50914, tint: 0xff3b45, path: "m5.398 0 8.348 23.602c2.346 .059 4.856 .398 4.856 .398L10.113 0H5.398zm8.489 0v9.172l4.715 13.33V0h-4.715zM5.398 1.5V24c1.873 -.225 2.81 -.312 4.715 -.398V14.83L5.398 1.5z", word: "", size: 0.62 },
    Service { name: "Disney+", says: &["Disney+", "Disney Plus"], tile: (0x1a3fa8, 0x050b2e), ink: 0xffffff, tint: 0x6fa0ff, path: "M2.6 9.4C6.4 4.2 14.6 3 21.6 8 14.8 4.9 7.4 5.6 2.6 9.4Z", word: "D+", size: 0.86 },
    Service { name: "Prime Video", says: &["Prime Video", "Amazon Prime Video"], tile: (0x1e9bff, 0x0b5fcf), ink: 0xffffff, tint: 0x4db4ff, path: "M5.6 16.2C9.4 18.9 14.8 18.9 18.4 16.4 15 20.4 8.8 20.6 5.6 16.2Z", word: "prime", size: 0.9 },
    Service { name: "YouTube Music", says: &["YouTube Music"], tile: (0xffffff, 0xf1f1f4), ink: 0xff0033, tint: 0xff4d5e, path: "M12 0C5.376 0 0 5.376 0 12s5.376 12 12 12 12 -5.376 12 -12S18.624 0 12 0zm0 19.104c-3.924 0 -7.104 -3.18 -7.104 -7.104S8.076 4.896 12 4.896s7.104 3.18 7.104 7.104 -3.18 7.104 -7.104 7.104zm0 -13.332c-3.432 0 -6.228 2.796 -6.228 6.228S8.568 18.228 12 18.228s6.228 -2.796 6.228 -6.228S15.432 5.772 12 5.772zM9.684 15.54V8.46L15.816 12l-6.132 3.54z", word: "", size: 0.66 },
    Service { name: "YouTube", says: &["YouTube"], tile: (0xffffff, 0xf1f1f4), ink: 0xff0033, tint: 0xff4d5e, path: "M23.498 6.186a3.016 3.016 0 0 0 -2.122 -2.136C19.505 3.545 12 3.545 12 3.545s-7.505 0 -9.377 .505A3.017 3.017 0 0 0 .502 6.186C0 8.07 0 12 0 12s0 3.93 .502 5.814a3.016 3.016 0 0 0 2.122 2.136c1.871 .505 9.376 .505 9.376 .505s7.505 0 9.377 -.505a3.015 3.015 0 0 0 2.122 -2.136C24 15.93 24 12 24 12s0 -3.93 -.502 -5.814zM9.545 15.568V8.432L15.818 12l-6.273 3.568z", word: "", size: 0.72 },
    Service { name: "Twitch", says: &["Twitch"], tile: (0xa06bff, 0x7d36f0), ink: 0xffffff, tint: 0xb48cff, path: "M11.571 4.714h1.715v5.143H11.57zm4.715 0H18v5.143h-1.714zM6 0L1.714 4.286v15.428h5.143V24l4.286 -4.286h3.428L22.286 12V0zm14.571 11.143l-3.428 3.428h-3.429l-3 3v-3H6.857V1.714h13.714Z", word: "", size: 0.58 },
    Service { name: "Crunchyroll", says: &["Crunchyroll"], tile: (0xff8b3d, 0xf26a10), ink: 0xffffff, tint: 0xff8f45, path: "M2.909 13.436C2.914 7.61 7.642 2.893 13.468 2.898c5.576 .005 10.137 4.339 10.51 9.819q.021 -.351 .022 -.706C24.007 5.385 18.64 .006 12.012 0S.007 5.36 0 11.988 5.36 23.994 11.988 24q.412 0 .815 -.027c-5.526 -.338 -9.9 -4.928 -9.894 -10.538Zm16.284 .155a4.1 4.1 0 0 1 -4.095 -4.103 4.1 4.1 0 0 1 2.712 -3.855 8.95 8.95 0 0 0 -4.187 -1.037 9.007 9.007 0 1 0 8.997 9.016q-.001 -.847 -.15 -1.651a4.1 4.1 0 0 1 -3.278 1.63Z", word: "", size: 0.64 },
    Service { name: "HBO Max", says: &["HBO Max", "Max"], tile: (0x3a1fb8, 0x0d0636), ink: 0xffffff, tint: 0x9d8bff, path: "M3.784 8.716c-.655 0 -1.32 .29 -2.173 .946v-.78H0v6.236h1.715V11.24c.749 -.592 1.091 -.78 1.372 -.78 .333 0 .551 .209 .551 .729v3.928h1.715V11.23c.748 -.582 1.081 -.769 1.372 -.769 .333 0 .55 .208 .55 .728v3.928H8.99v-4.53c0 -1.403 -.8 -1.871 -1.57 -1.871 -.654 0 -1.32 .27 -2.192 .936 -.28 -.697 -.894 -.936 -1.444 -.936zm8.689 0c-1.705 0 -3.118 1.466 -3.118 3.284 0 1.82 1.413 3.285 3.118 3.285 .842 0 1.57 -.312 2.131 -.988v.82h1.632V8.883h-1.632v.822c-.561 -.676 -1.29 -.988 -2.131 -.988zm4.064 .166c.707 1.102 1.507 2.09 2.443 3.077a26.593 26.593 0 0 0 -2.443 3.16h2.069a13.603 13.603 0 0 1 1.673 -2.183 14.067 14.067 0 0 1 1.632 2.182H24a25.142 25.142 0 0 0 -2.432 -3.16A23.918 23.918 0 0 0 24 8.883h-2.047a14.65 14.65 0 0 1 -1.674 2.11 13.357 13.357 0 0 1 -1.674 -2.11zm-3.804 1.279c1.018 0 1.84 .82 1.84 1.84a1.837 1.837 0 0 1 -1.84 1.839c-1.019 0 -1.84 -.82 -1.84 -1.84 0 -1.018 .821 -1.84 1.84 -1.84zm0 .415c-.78 0 -1.414 .633 -1.414 1.423s.634 1.424 1.413 1.424c.78 0 1.414 -.634 1.414 -1.424s-.634 -1.424 -1.414 -1.424z", word: "", size: 0.8 },
    Service { name: "Apple TV", says: &["Apple TV", "Apple TV+"], tile: (0x2c2c30, 0x000000), ink: 0xffffff, tint: 0xe6e6ea, path: "M20.57 17.735h-1.815l-3.34 -9.203h1.633l2.02 5.987c.075 .231 .273 .9 .586 2.012l.297 -.997 .33 -1.006 2.094 -6.004H24zm-5.344 -.066a5.76 5.76 0 0 1 -1.55 .207c-1.23 0 -1.84 -.693 -1.84 -2.087V9.646h-1.063V8.532h1.121V7.081l1.476 -.602v2.062h1.707v1.113H13.38v5.805c0 .446 .074 .75 .214 .932 .14 .182 .396 .264 .75 .264 .207 0 .495 -.041 .883 -.115zm-7.29 -5.343c.017 1.764 1.55 2.358 1.567 2.366 -.017 .042 -.248 .842 -.808 1.658 -.487 .71 -.99 1.418 -1.79 1.435 -.783 .016 -1.03 -.462 -1.93 -.462 -.89 0 -1.17 .445 -1.913 .478 -.758 .025 -1.344 -.775 -1.838 -1.484 -.998 -1.451 -1.765 -4.098 -.734 -5.88 .51 -.89 1.426 -1.451 2.416 -1.46 .75 -.016 1.468 .512 1.93 .512 .461 0 1.327 -.627 2.234 -.536 .38 .016 1.452 .157 2.136 1.154 -.058 .033 -1.278 .743 -1.27 2.219M6.468 7.988c.404 -.495 .685 -1.18 .61 -1.864 -.585 .025 -1.294 .388 -1.723 .883 -.38 .437 -.71 1.138 -.619 1.806 .652 .05 1.328 -.338 1.732 -.825Z", word: "", size: 0.72 },
    Service { name: "Paramount+", says: &["Paramount+"], tile: (0x2f86ff, 0x0050e0), ink: 0xffffff, tint: 0x5c9dff, path: "M16.347 21.373c.057 -.084 .151 -.314 -.025 -.74l-.53 -1.428c-.073 -.182 .084 -.293 .19 -.173 0 0 1.004 1.157 1.264 1.64l.495 .822c.425 .028 1.6 .06 2.732 .06a3.26 3.26 0 0 1 -.316 -.364c-1.93 -2.392 -3.154 -3.724 -3.166 -3.737 -.391 -.426 -.572 -.508 -.87 -.643a4.82 4.82 0 0 1 -.138 -.065v.364c0 .047 -.057 .073 -.086 .022l-2.846 -5.001a1.598 1.598 0 0 0 -.508 -.587l-.277 -.194 -1.354 3.123c.212 0 .354 .216 .27 .409l-1.25 2.893h1.147c.443 0 .883 .087 1.294 .255l.302 .125s-.913 1.878 -.913 2.867c0 .181 .028 .362 .075 .534h2.104l-.096 -.595s1.266 .294 2.502 .413M12 2.437c-6.627 0 -12 5.373 -12 12 0 2.669 .873 5.133 2.346 7.126 .503 -.218 .783 -.542 .983 -.791l2.234 -2.858a.467 .467 0 0 1 .179 -.138l.336 -.146 3.674 -4.659 .534 -.417 1.094 -1.524a.482 .482 0 0 1 .101 -.102l.478 -.347a.34 .34 0 0 1 .398 -.004l.578 .407c.308 .216 .557 .504 .726 .84l2.322 4.077c.051 .09 .09 .129 .182 .174 .454 .227 .732 .268 1.33 .913 .277 .304 1.495 1.666 3.203 3.784 .236 .318 .538 .588 .963 .783A11.948 11.948 0 0 0 24 14.437c0 -6.627 -5.373 -12 -12 -12M3.236 15.1l-.778 -.253 -.48 .662v-.818l-.778 -.253 .778 -.253v-.818l.48 .662 .778 -.253 -.48 .662Zm-.185 2.676 -.252 .778 -.253 -.778h-.818l.661 -.481 -.253 -.777 .663 .48 .66 -.48 -.252 .777 .662 .481Zm.156 -6.195 .253 .778 -.661 -.48 -.663 .48 .253 -.778 -.66 -.48h.817l.253 -.778 .252 .777h.818Zm1.314 -1.76L4.04 9.16l-.778 .253 .48 -.661 -.48 -.663 .778 .254 .48 -.662v.818l.778 .253 -.777 .252Zm2.045 -2.862 -.253 .777 -.252 -.777h-.818l.662 -.48 -.253 -.778 .661 .48 .661 -.48 -.252 .777 .662 .48Zm2.577 -1.313 -.48 .661V5.49l-.779 -.254 .778 -.253v-.817l.48 .66 .78 -.253 -.481 .663 .48 .66zm3.265 -.75 .253 .778 -.661 -.48 -.662 .48 .252 -.777 -.66 -.481h.818L12 3.637l.252 .778h.818zm2.93 .595v.816l-.481 -.661 -.777 .252 .48 -.662 -.48 -.662 .777 .253 .48 -.66v.817l.779 .252zm5.426 8.285 .778 .253 .48 -.662v.818l.778 .253 -.778 .253v.818l-.48 -.662 -.778 .253 .48 -.662zm-3.077 -6.04 -.253 -.777h-.818l.662 -.48 -.253 -.778 .662 .48 .662 -.48 -.254 .778 .662 .48h-.818zm1.792 2.086v-.818l-.777 -.252 .777 -.253V7.68l.481 .662 .777 -.254 -.48 .663 .48 .66 -.777 -.252zm1.469 1.278 .253 -.777 .254 .777h.816l-.66 .481 .252 .778 -.662 -.48 -.661 .48 .253 -.778 -.662 -.48zm.506 6.676 -.253 .778 -.253 -.778h-.817l.662 -.481 -.253 -.777 .66 .48 .663 -.48 -.253 .777 .661 .481zm-12.08 -.615 .76 -1.588c.024 -.048 -.032 -.108 -.067 -.067l-.664 .668c-.313 .329 -.847 1.25 -.95 1.421l-.808 1.335a.109 .109 0 0 1 .1 .162l-.739 1.238c-.18 .309 .145 .523 .189 .452 1.157 -1.868 1.832 -1.719 1.832 -1.719l.387 -.897c.022 -.047 -.001 -.1 -.05 -.12 -.12 -.05 -.316 -.27 .01 -.885z", word: "", size: 0.7 },
    Service { name: "Canal+", says: &["Canal+", "myCANAL"], tile: (0x2c2c30, 0x000000), ink: 0xffffff, tint: 0xe6e6ea, path: "", word: "C+", size: 0.8 },
    Service { name: "ADN", says: &["ADN", "Animation Digital Network"], tile: (0x21a8ff, 0x0a70d8), ink: 0xffffff, tint: 0x4db4ff, path: "", word: "ADN", size: 0.8 },
    Service { name: "TF1+", says: &["TF1+", "TF1"], tile: (0x2a49ff, 0xe4003a), ink: 0xffffff, tint: 0x8093ff, path: "", word: "TF1", size: 0.8 },
    Service { name: "M6+", says: &["M6+"], tile: (0x3a3a42, 0x0c0c10), ink: 0xffffff, tint: 0xe6e6ea, path: "", word: "M6+", size: 0.8 },
    Service { name: "france.tv", says: &["france.tv", "France TV"], tile: (0x33425e, 0x10182a), ink: 0xffffff, tint: 0x9fb4dd, path: "", word: "f.tv", size: 0.8 },
    Service { name: "Arte", says: &["ARTE"], tile: (0xff6a3c, 0xf0431a), ink: 0xffffff, tint: 0xff7d55, path: "", word: "arte", size: 0.8 },
    Service { name: "Hulu", says: &["Hulu"], tile: (0x1f2a26, 0x050807), ink: 0x1ce783, tint: 0x1ce783, path: "", word: "hulu", size: 0.8 },
    Service { name: "Plex", says: &["Plex"], tile: (0x34373d, 0x16181b), ink: 0xe5a00d, tint: 0xf0b232, path: "M3.987 8.409c-.96 0 -1.587 .28 -2.12 .933v-.72H0v8.88s.038 .018 .127 .037c.138 .03 .821 .187 1.331 -.249 .441 -.377 .542 -.814 .542 -1.318v-1.283c.533 .573 1.147 .813 2 .813 1.84 0 3.253 -1.493 3.253 -3.48 0 -2.12 -1.36 -3.613 -3.266 -3.613Zm16.748 5.595 .406 .591c.391 .614 .894 .906 1.492 .908 .621 -.012 1.064 -.562 1.226 -.755 0 0 -.307 -.27 -.686 -.72 -.517 -.614 -1.214 -1.755 -1.24 -1.803l-1.198 1.779Zm-3.205 -1.955c0 -2.08 -1.52 -3.64 -3.52 -3.64s-3.467 1.587 -3.467 3.573a3.48 3.48 0 0 0 3.507 3.52c1.413 0 2.626 -.84 3.253 -2.293h-2.04l-.093 .093c-.427 .4 -.72 .533 -1.227 .533 -.787 0 -1.373 -.506 -1.453 -1.266h4.986c.04 -.214 .054 -.307 .054 -.52Zm-7.671 -.219c0 .769 .11 1.701 .868 2.722l.056 .069c-.306 .526 -.742 .88 -1.248 .88 -.399 0 -.814 -.211 -1.138 -.579a2.177 2.177 0 0 1 -.538 -1.441V6.409H9.86l-.001 5.421Zm9.283 3.46h-2.39l2.247 -3.332 -2.247 -3.335h2.39l2.248 3.335 -2.248 3.332Zm1.593 -1.286Zm-17.162 -.342c-.933 0 -1.68 -.773 -1.68 -1.72s.76 -1.666 1.68 -1.666c.92 0 1.68 .733 1.68 1.68 0 .946 -.733 1.706 -1.68 1.706Zm18.361 -1.974L24 8.622h-2.391l-.87 1.293 1.195 1.773Zm-9.404 -.466c.16 -.706 .72 -1.133 1.493 -1.133 .773 0 1.373 .467 1.507 1.133h-3Z", word: "", size: 0.74 },
    Service { name: "Kick", says: &["Kick"], tile: (0x1d221b, 0x060805), ink: 0x53fc18, tint: 0x53fc18, path: "M1.333 0h8v5.333H12V2.667h2.667V0h8v8H20v2.667h-2.667v2.666H20V16h2.667v8h-8v-2.667H12v-2.666H9.333V24h-8Z", word: "", size: 0.52 },
    Service { name: "Dailymotion", says: &["Dailymotion"], tile: (0x2c2c30, 0x0a0a0a), ink: 0xffffff, tint: 0x5cb8ff, path: "M21.823 7.327a11.928 11.928 0 0 0 -2.606 -3.814 12.126 12.126 0 0 0 -3.866 -2.57A12.246 12.246 0 0 0 10.617 0H1.831a.602 .602 0 0 0 -.609 .603v3.764c0 .162 .064 .312 .179 .426l4.164 4.123a.612 .612 0 0 0 .439 .177h4.56c.806 0 1.56 .313 2.125 .88 .557 .559 .856 1.296 .843 2.075 -.029 1.571 -1.343 2.849 -2.931 2.849h-6.74a.613 .613 0 0 0 -.432 .176 .619 .619 0 0 0 -.178 .427v3.764c0 .162 .063 .312 .178 .427l4.139 4.099a.647 .647 0 0 0 .476 .21h2.572a12.276 12.276 0 0 0 4.733 -.945 12.145 12.145 0 0 0 3.866 -2.571 11.959 11.959 0 0 0 2.607 -3.813c.633 -1.479 .956 -3.051 .956 -4.67 0 -1.619 -.321 -3.19 -.956 -4.669l.001 -.005ZM2.441 4.118V1.982l2.945 2.755 .001 2.297 -2.946 -2.916Zm4.975 17.813 -2.945 -2.917v-2.137l2.945 2.755v2.299Zm-2.004 -5.832h5.19c2.248 0 4.107 -1.807 4.147 -4.03a4.027 4.027 0 0 0 -1.192 -2.937 4.203 4.203 0 0 0 -2.996 -1.239H6.606V5.216h3.996c1.831 0 3.553 .706 4.849 1.986a6.724 6.724 0 0 1 -.152 9.736 6.875 6.875 0 0 1 -4.697 1.84H8.275L5.412 16.1v-.001Zm15.289 .1a10.753 10.753 0 0 1 -2.345 3.431 10.91 10.91 0 0 1 -3.48 2.314 11.018 11.018 0 0 1 -4.26 .847H8.633v-2.814h1.916c2.145 0 4.161 -.802 5.675 -2.254a7.88 7.88 0 0 0 2.451 -5.728c0 -2.177 -.87 -4.21 -2.451 -5.728 -1.514 -1.454 -3.528 -2.254 -5.675 -2.254h-4.16L3.383 1.202h7.234c1.479 0 2.911 .285 4.259 .847a10.957 10.957 0 0 1 3.48 2.313 10.769 10.769 0 0 1 2.345 3.432c.571 1.33 .86 2.743 .86 4.202 0 1.46 -.289 2.873 -.86 4.203Z", word: "", size: 0.62 },
    Service { name: "Vimeo", says: &["Vimeo"], tile: (0x2bc4f5, 0x0f9fd0), ink: 0xffffff, tint: 0x3fcaf7, path: "M23.9765 6.4168c-.105 2.338 -1.739 5.5429 -4.894 9.6088 -3.2679 4.247 -6.0258 6.3699 -8.2898 6.3699 -1.409 0 -2.578 -1.294 -3.553 -3.881l-1.9179 -7.1138c-.719 -2.584 -1.488 -3.878 -2.312 -3.878 -.179 0 -.806 .378 -1.8809 1.132l-1.129 -1.457a315.06 315.06 0 0 0 3.501 -3.1279c1.579 -1.368 2.765 -2.085 3.5539 -2.159 1.867 -.18 3.016 1.1 3.447 3.838 .465 2.953 .789 4.789 .971 5.5069 .5389 2.45 1.1309 3.674 1.7759 3.674 .502 0 1.256 -.796 2.265 -2.385 1.004 -1.589 1.54 -2.797 1.612 -3.628 .144 -1.371 -.395 -2.061 -1.614 -2.061 -.574 0 -1.167 .121 -1.777 .391 1.186 -3.8679 3.434 -5.7568 6.7619 -5.6368 2.4729 .06 3.6279 1.664 3.4929 4.7969z", word: "", size: 0.6 },
    Service { name: "Spotify", says: &["Spotify"], tile: (0x1c211e, 0x070908), ink: 0x1ed760, tint: 0x1ed760, path: "M12 0C5.4 0 0 5.4 0 12s5.4 12 12 12 12 -5.4 12 -12S18.66 0 12 0zm5.521 17.34c-.24 .359 -.66 .48 -1.021 .24 -2.82 -1.74 -6.36 -2.101 -10.561 -1.141 -.418 .122 -.779 -.179 -.899 -.539 -.12 -.421 .18 -.78 .54 -.9 4.56 -1.021 8.52 -.6 11.64 1.32 .42 .18 .479 .659 .301 1.02zm1.44 -3.3c-.301 .42 -.841 .6 -1.262 .3 -3.239 -1.98 -8.159 -2.58 -11.939 -1.38 -.479 .12 -1.02 -.12 -1.14 -.6 -.12 -.48 .12 -1.021 .6 -1.141C9.6 9.9 15 10.561 18.72 12.84c.361 .181 .54 .78 .241 1.2zm.12 -3.36C15.24 8.4 8.82 8.16 5.16 9.301c-.6 .179 -1.2 -.181 -1.38 -.721 -.18 -.601 .18 -1.2 .72 -1.381 4.26 -1.26 11.28 -1.02 15.721 1.621 .539 .3 .719 1.02 .419 1.56 -.299 .421 -1.02 .599 -1.559 .3z", word: "", size: 0.68 },
    Service { name: "Deezer", says: &["Deezer"], tile: (0xb04dff, 0x8a1ff0), ink: 0xffffff, tint: 0xbd70ff, path: "", word: "D", size: 0.8 },
    Service { name: "SoundCloud", says: &["SoundCloud"], tile: (0xff7a2e, 0xf25200), ink: 0xffffff, tint: 0xff7d3a, path: "M23.999 14.165c-.052 1.796 -1.612 3.169 -3.4 3.169h-8.18a.68 .68 0 0 1 -.675 -.683V7.862a.747 .747 0 0 1 .452 -.724s.75 -.513 2.333 -.513a5.364 5.364 0 0 1 2.763 .755 5.433 5.433 0 0 1 2.57 3.54c.282 -.08 .574 -.121 .868 -.12 .884 0 1.73 .358 2.347 .992s.948 1.49 .922 2.373ZM10.721 8.421c.247 2.98 .427 5.697 0 8.672a.264 .264 0 0 1 -.53 0c-.395 -2.946 -.22 -5.718 0 -8.672a.264 .264 0 0 1 .53 0ZM9.072 9.448c.285 2.659 .37 4.986 -.006 7.655a.277 .277 0 0 1 -.55 0c-.331 -2.63 -.256 -5.02 0 -7.655a.277 .277 0 0 1 .556 0Zm-1.663 -.257c.27 2.726 .39 5.171 0 7.904a.266 .266 0 0 1 -.532 0c-.38 -2.69 -.257 -5.21 0 -7.904a.266 .266 0 0 1 .532 0Zm-1.647 .77a26.108 26.108 0 0 1 -.008 7.147 .272 .272 0 0 1 -.542 0 27.955 27.955 0 0 1 0 -7.147 .275 .275 0 0 1 .55 0Zm-1.67 1.769c.421 1.865 .228 3.5 -.029 5.388a.257 .257 0 0 1 -.514 0c-.21 -1.858 -.398 -3.549 0 -5.389a.272 .272 0 0 1 .543 0Zm-1.655 -.273c.388 1.897 .26 3.508 -.01 5.412 -.026 .28 -.514 .283 -.54 0 -.244 -1.878 -.347 -3.54 -.01 -5.412a.283 .283 0 0 1 .56 0Zm-1.668 .911c.4 1.268 .257 2.292 -.026 3.572a.257 .257 0 0 1 -.514 0c-.241 -1.262 -.354 -2.312 -.023 -3.572a.283 .283 0 0 1 .563 0Z", word: "", size: 0.72 },
    Service { name: "Apple Music", says: &["Apple Music"], tile: (0xffffff, 0xf4f4f6), ink: 0xfa243c, tint: 0xff5468, path: "M23.994 6.124a9.23 9.23 0 0 0 -.24 -2.19c-.317 -1.31 -1.062 -2.31 -2.18 -3.043a5.022 5.022 0 0 0 -1.877 -.726 10.496 10.496 0 0 0 -1.564 -.15c-.04 -.003 -.083 -.01 -.124 -.013H5.986c-.152 .01 -.303 .017 -.455 .026 -.747 .043 -1.49 .123 -2.193 .4 -1.336 .53 -2.3 1.452 -2.865 2.78 -.192 .448 -.292 .925 -.363 1.408 -.056 .392 -.088 .785 -.1 1.18 0 .032 -.007 .062 -.01 .093v12.223c.01 .14 .017 .283 .027 .424 .05 .815 .154 1.624 .497 2.373 .65 1.42 1.738 2.353 3.234 2.801 .42 .127 .856 .187 1.293 .228 .555 .053 1.11 .06 1.667 .06h11.03a12.5 12.5 0 0 0 1.57 -.1c.822 -.106 1.596 -.35 2.295 -.81a5.046 5.046 0 0 0 1.88 -2.207c.186 -.42 .293 -.87 .37 -1.324 .113 -.675 .138 -1.358 .137 -2.04 -.002 -3.8 0 -7.595 -.003 -11.393zm-6.423 3.99v5.712c0 .417 -.058 .827 -.244 1.206 -.29 .59 -.76 .962 -1.388 1.14 -.35 .1 -.706 .157 -1.07 .173 -.95 .045 -1.773 -.6 -1.943 -1.536a1.88 1.88 0 0 1 1.038 -2.022c.323 -.16 .67 -.25 1.018 -.324 .378 -.082 .758 -.153 1.134 -.24 .274 -.063 .457 -.23 .51 -.516a.904 .904 0 0 0 .02 -.193c0 -1.815 0 -3.63 -.002 -5.443a.725 .725 0 0 0 -.026 -.185c-.04 -.15 -.15 -.243 -.304 -.234 -.16 .01 -.318 .035 -.475 .066 -.76 .15 -1.52 .303 -2.28 .456l-2.325 .47 -1.374 .278c-.016 .003 -.032 .01 -.048 .013 -.277 .077 -.377 .203 -.39 .49 -.002 .042 0 .086 0 .13 -.002 2.602 0 5.204 -.003 7.805 0 .42 -.047 .836 -.215 1.227 -.278 .64 -.77 1.04 -1.434 1.233 -.35 .1 -.71 .16 -1.075 .172 -.96 .036 -1.755 -.6 -1.92 -1.544 -.14 -.812 .23 -1.685 1.154 -2.075 .357 -.15 .73 -.232 1.108 -.31 .287 -.06 .575 -.116 .86 -.177 .383 -.083 .583 -.323 .6 -.714v-.15c0 -2.96 0 -5.922 .002 -8.882 0 -.123 .013 -.25 .042 -.37 .07 -.285 .273 -.448 .546 -.518 .255 -.066 .515 -.112 .774 -.165 .733 -.15 1.466 -.296 2.2 -.444l2.27 -.46c.67 -.134 1.34 -.27 2.01 -.403 .22 -.043 .442 -.088 .663 -.106 .31 -.025 .523 .17 .554 .482 .008 .073 .012 .148 .012 .223 .002 1.91 .002 3.822 0 5.732z", word: "", size: 0.84 },
    Service { name: "Tidal", says: &["TIDAL"], tile: (0x2c2c30, 0x000000), ink: 0xffffff, tint: 0xe6e6ea, path: "M12.012 3.992L8.008 7.996 4.004 3.992 0 7.996 4.004 12l4.004 -4.004L12.012 12l-4.004 4.004 4.004 4.004 4.004 -4.004L12.012 12l4.004 -4.004 -4.004 -4.004zM16.042 7.996l3.979 -3.979L24 7.996l-3.979 3.979z", word: "", size: 0.62 },
];

#[cfg(test)]
mod tests {
    use super::*;
    fn name(app: &str, title: &str, artist: &str, windows: &[&str]) -> Option<&'static str> {
        of(app, title, artist, windows.iter().copied()).map(|s| s.name)
    }
    #[test]
    fn a_page_without_an_artist_says_whose_it_is() {
        assert_eq!(name("Brave", "Netflix", "", &["Netflix - Brave"]), Some("Netflix"));
        assert_eq!(name("chrome.exe", "Loki | Disney+", "", &[]), Some("Disney+"));
        assert_eq!(name("MSEdge", "Prime Video: The Boys", "", &[]), Some("Prime Video"));
        assert_eq!(name("Brave", "One Piece - Regarder sur Crunchyroll", "", &[]), Some("Crunchyroll"));
        assert_eq!(name("Brave", "Netflix - Official Trailer - YouTube", "", &[]), Some("YouTube"));
        assert_eq!(name("Brave", "Mad Max", "", &["Mad Max - Brave"]), None);
        assert_eq!(name("Brave", "A lecture", "", &["A lecture - Brave"]), None);
    }
    #[test]
    fn a_window_tells_where_a_work_plays() {
        assert_eq!(name("Brave", "Trailer | Netflix", "Somebody", &["(3) Trailer | Netflix - YouTube - Brave"]), Some("YouTube"));
        assert_eq!(name("Firefox", "Song", "Band", &["Song - YouTube Music \u{2014} Mozilla Firefox"]), Some("YouTube Music"));
        assert_eq!(name("MSEdge", "Song", "Band", &["Song - YouTube - Personal \u{2013} Microsoft Edge"]), Some("YouTube"));
        // Edge counts the other tabs before its profile.
        assert_eq!(name("MSEdge", "Song", "Band", &["Song - YouTube and 3 more pages - Personal \u{2013} Microsoft Edge"]), Some("YouTube"));
        assert_eq!(name("MSEdge", "Song", "Band", &["Song - YouTube et 3 pages de plus - Personnel \u{2013} Microsoft Edge"]), Some("YouTube"));
        // Another window is no witness.
        assert_eq!(name("Brave", "Song", "Band", &["Other - YouTube - Brave"]), None);
    }
    #[test]
    fn only_browsers_play_for_others() {
        assert_eq!(name("Spotify.exe", "Netflix", "", &[]), None);
        assert!(browser("Brave") && browser("chrome.exe") && browser("MSEdge") && browser("308046B0AF4A39CB") && browser("Mozilla.Firefox"));
        assert!(!browser("Search") && !browser("Spotify.exe") && !browser(""));
    }
    #[test]
    fn the_rest_of_a_title_is_the_work() {
        let s = |n: &str| ALL.iter().find(|s| s.name == n).unwrap();
        assert_eq!(s("Disney+").strip("Loki | Disney+"), Some("Loki"));
        assert_eq!(s("Prime Video").strip("Prime Video: The Boys"), Some("The Boys"));
        assert_eq!(s("Netflix").strip("Netflix"), Some(""));
        assert_eq!(s("Netflix").strip("Loki | Disney+"), None);
        assert!(ALL.iter().all(|s| !s.path.is_empty() || !s.word.is_empty()));
    }
}
