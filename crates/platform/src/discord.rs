//! Mute and deafen in Discord's desktop client, through the two switches of its own window that screen readers
//! use. No keys are sent, and the microphone and the volume of Windows stay as they are.
use crate::util::{self, hwnd, process_path};
use crate::{wins, Post};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Mute,
    Deafen,
}

/// What the switches of a window say.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Voice {
    pub window: isize,
    pub muted: bool,
    pub deafened: bool,
}
impl Voice {
    pub fn on(self, a: Action) -> bool {
        match a {
            Action::Mute => self.muted,
            Action::Deafen => self.deafened,
        }
    }
}

pub enum Cmd {
    /// Keep an eye on the first of these windows that has the switches; on nothing if there are none.
    Watch(Vec<isize>),
    /// Turn a switch on or off, as asked at that moment. A second click asks for the same again, so it cannot
    /// open a microphone that was just muted.
    Set(isize, Action, bool, Instant),
    /// Turn a switch over in the first of these windows that has it, without anybody looking at it.
    Flip(Vec<isize>, Action, Instant),
}

pub struct Update {
    pub voice: Option<Voice>,
    /// What was asked for did not happen.
    pub failed: bool,
    /// What a `Flip` led to.
    pub now: Option<(Action, bool)>,
}

/// Is this the desktop client?
pub fn is_client(exe: &str) -> bool {
    let name = exe.rsplit('\\').next().unwrap_or("");
    ["Discord.exe", "DiscordPTB.exe", "DiscordCanary.exe"].iter().any(|n| name.eq_ignore_ascii_case(n))
}

struct Switches {
    voice: Voice,
    mute: IUIAutomationTogglePattern,
    deafen: IUIAutomationTogglePattern,
}

/// UI Automation gives a control the focus before it uses it, which would bring Discord to the front. One that
/// cannot be told not to is not used at all.
fn automation() -> Option<IUIAutomation2> {
    unsafe {
        let u: IUIAutomation2 = CoCreateInstance(&CUIAutomation8, None, CLSCTX_INPROC_SERVER).ok()?;
        u.SetAutoSetFocus(false).ok()?;
        // A client that hangs should not hold up what is asked for next.
        let _ = u.SetTransactionTimeout(2000);
        (!u.AutoSetFocus().ok()?.as_bool()).then_some(u)
    }
}

/// Which of the switches in a window, given by class and name, are mute and deafen. They have no ids, and their names
/// depend on the language of Discord. But their class starts with a name from its source, and mute comes first.
/// Anything else than exactly these two means that Discord has changed, and then nothing is guessed.
fn pick(all: &[(String, String)]) -> Option<(usize, usize)> {
    let audio = |c: &str| c.split(' ').any(|t| t.starts_with("audioButton"));
    let mut own = all.iter().enumerate().filter(|(_, s)| audio(&s.0));
    let (Some((m, mute)), Some((d, deafen)), None) = (own.next(), own.next(), own.next()) else { return None };
    let swapped = ["Deafen", "Undeafen"].contains(&mute.1.as_str()) || ["Mute", "Unmute"].contains(&deafen.1.as_str());
    (!swapped).then_some((m, d))
}

/// Mute and deafen in a window.
fn find(u: &IUIAutomation2, window: isize) -> Option<[IUIAutomationElement; 2]> {
    unsafe {
        let is = |p, v| u.CreatePropertyCondition(p, &v);
        let button = is(UIA_ControlTypePropertyId, VARIANT::from(UIA_ButtonControlTypeId.0)).ok()?;
        let toggle = is(UIA_IsTogglePatternAvailablePropertyId, VARIANT::from(true)).ok()?;
        let found = u.ElementFromHandle(hwnd(window)).ok()?.FindAll(TreeScope_Descendants, &u.CreateAndCondition(&button, &toggle).ok()?).ok()?;
        let all: Vec<IUIAutomationElement> = (0..found.Length().ok()?).filter_map(|i| found.GetElement(i).ok()).collect();
        let text = |s: Result<BSTR>| s.map(|s| s.to_string()).unwrap_or_default();
        let named: Vec<_> = all.iter().map(|e| (text(e.CurrentClassName()), text(e.CurrentName()))).collect();
        let (m, d) = pick(&named)?;
        // Both are in the row with the name of the user.
        let walker = u.RawViewWalker().ok()?;
        let row = |i: usize| walker.GetParentElement(&all[i]);
        let same = u.CompareElements(&row(m).ok()?, &row(d).ok()?).ok()?.as_bool();
        same.then(|| [all[m].clone(), all[d].clone()])
    }
}
fn state(e: &IUIAutomationElement) -> Option<(IUIAutomationTogglePattern, bool)> {
    unsafe {
        let t: IUIAutomationTogglePattern = e.GetCurrentPatternAs(UIA_TogglePatternId).ok()?;
        let s = t.CurrentToggleState().ok()?;
        (s == ToggleState_On || s == ToggleState_Off).then_some((t, s == ToggleState_On))
    }
}

/// How long Discord takes to bring the tree up to date.
const FRESH: Duration = Duration::from_millis(80);

fn switches(u: &IUIAutomation2, window: isize) -> Option<Switches> {
    let [mute, deafen] = find(u, window)?;
    // While Discord is minimized or covered it draws nothing, and the tree stays as it was: it may say that the
    // microphone is open long after a key muted it. Before it does anything it is asked for, it catches up. So it is
    // asked to scroll to a button that is in view anyway.
    unsafe {
        let s: IUIAutomationScrollItemPattern = mute.GetCurrentPatternAs(UIA_ScrollItemPatternId).ok()?;
        s.ScrollIntoView().ok()?;
    }
    std::thread::sleep(FRESH);
    let ((mute, muted), (deafen, deafened)) = (state(&mute)?, state(&deafen)?);
    Some(Switches { voice: Voice { window, muted, deafened }, mute, deafen })
}
fn read(u: &IUIAutomation2, window: isize) -> Option<Switches> {
    // The handle may belong to somebody else by now.
    let own = process_path(wins::pid(hwnd(window))).is_some_and(|p| is_client(&p));
    own.then(|| switches(u, window)).flatten()
}

/// Whether the switch is where it should be in the end.
fn set(read: impl Fn() -> Option<Switches>, a: Action, on: bool) -> bool {
    let Some(s) = read() else { return false };
    if s.voice.on(a) == on {
        return true;
    }
    let switch = match a {
        Action::Mute => s.mute,
        Action::Deafen => s.deafen,
    };
    if unsafe { switch.Toggle() }.is_err() {
        return false;
    }
    // It takes a moment to answer. Never try again: that could turn it back.
    (0..6).any(|_| read().is_some_and(|s| s.voice.on(a) == on))
}

/// Turn a switch over, and tell where it is then.
fn flip(u: &IUIAutomation2, windows: &[isize], a: Action) -> Option<bool> {
    // The first look may come too early here as well.
    let (w, s) = (0..8).find_map(|n| {
        if n > 0 {
            std::thread::sleep(Duration::from_millis(150));
        }
        windows.iter().find_map(|w| Some((*w, read(u, *w)?)))
    })?;
    let on = !s.voice.on(a);
    set(|| read(u, w), a, on).then_some(on)
}

/// How long what was asked for is still wanted, if something held it up.
const PATIENCE: Duration = Duration::from_millis(1500);

pub fn start(post: Post<Update>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    util::thread("discord", move || {
        let mut windows: Vec<isize> = vec![];
        let mut client = None;
        let mut last = None;
        let mut missed = 0;
        loop {
            // Discord builds the tree for screen readers only when somebody asks, so the first look may come too early.
            let wait = Duration::from_millis(if last.is_none() && missed < 8 { 150 } else { 1000 });
            let cmd = if windows.is_empty() { rx.recv().map_err(|_| RecvTimeoutError::Disconnected) } else { rx.recv_timeout(wait) };
            let (mut failed, mut asked, mut now) = (false, false, None);
            match cmd {
                Ok(Cmd::Watch(w)) => {
                    client = if w.is_empty() { None } else { client.or_else(automation) };
                    // The first answer is always told, even if there are no switches.
                    asked = !w.is_empty();
                    (windows, last, missed) = (w, None, 0);
                }
                Ok(Cmd::Set(w, a, on, at)) => failed = at.elapsed() > PATIENCE || !client.as_ref().is_some_and(|u| set(|| read(u, w), a, on)),
                Ok(Cmd::Flip(w, a, at)) => {
                    client = client.or_else(automation);
                    now = client.as_ref().filter(|_| at.elapsed() <= PATIENCE).and_then(|u| flip(u, &w, a)).map(|on| (a, on));
                    failed = now.is_none();
                }
                Err(RecvTimeoutError::Timeout) => {}
                Err(RecvTimeoutError::Disconnected) => break,
            }
            let voice = client.as_ref().and_then(|u| windows.iter().find_map(|w| read(u, *w))).map(|s| s.voice);
            missed = if voice.is_some() { 0 } else { missed + 1 };
            if voice != last || failed || asked {
                last = voice;
                post(Update { voice, failed, now });
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;
    use std::rc::Rc;

    #[test]
    fn only_the_desktop_client_counts() {
        for exe in [r"C:\L\Discord\app-1.0.9275\Discord.exe", r"C:\L\DISCORDPTB.EXE", "DiscordCanary.exe"] {
            assert!(is_client(exe), "{exe}");
        }
        for exe in ["", "msedge.exe", "NotDiscord.exe", "DiscordSystemHelper.exe", r"C:\Discord.exe\Update.exe"] {
            assert!(!is_client(exe), "{exe}");
        }
    }

    #[test]
    fn mute_and_deafen_are_found_or_nothing_is() {
        let of = |v: &[(&str, &str)]| pick(&v.iter().map(|(c, n)| (c.to_string(), n.to_string())).collect::<Vec<_>>());
        const AUDIO: &str = "button_Y-8oZW audioButtonWithMenu_gKpIZP enabled_Y-8oZW";
        // As Discord 1.0.9275 has them in a call, with the switch for noise in front.
        assert_eq!(of(&[("button_9U6LUN buttonColor_9U6LUN", ""), (AUDIO, "Mute"), (AUDIO, "Deafen")]), Some((1, 2)));
        assert_eq!(of(&[(AUDIO, "Stummschalten"), (AUDIO, "Ein- und Ausgabe deaktivieren")]), Some((0, 1)));
        assert_eq!(of(&[(AUDIO, "Unmute"), (AUDIO, "Undeafen")]), Some((0, 1)));
        // The other way round, too few, too many, or a switch that is only called the same.
        assert_eq!(of(&[(AUDIO, "Deafen"), (AUDIO, "Mute")]), None);
        assert_eq!(of(&[(AUDIO, "Mute")]), None);
        assert_eq!(of(&[(AUDIO, "Mute"), (AUDIO, "Deafen"), (AUDIO, "Mute")]), None);
        assert_eq!(of(&[("button_1", "Mute"), ("button_1", "Deafen")]), None);
        assert_eq!(of(&[]), None);
    }

    /// Whether it is on, and how often it was used.
    type Used = Rc<(Cell<bool>, Cell<u32>)>;
    /// A switch that may be stuck.
    #[implement(IUIAutomationTogglePattern)]
    struct Fake(Used, bool);
    #[allow(non_snake_case)]
    impl IUIAutomationTogglePattern_Impl for Fake_Impl {
        fn Toggle(&self) -> Result<()> {
            self.0 .1.set(self.0 .1.get() + 1);
            self.0 .0.set(self.0 .0.get() ^ !self.1);
            Ok(())
        }
        fn CurrentToggleState(&self) -> Result<ToggleState> {
            Ok(if self.0 .0.get() { ToggleState_On } else { ToggleState_Off })
        }
        fn CachedToggleState(&self) -> Result<ToggleState> {
            self.CurrentToggleState()
        }
    }

    #[test]
    fn asking_twice_does_not_turn_it_back() {
        let (mute, deafen): (Used, Used) = Default::default();
        let at = |stuck: bool| {
            let (mute, deafen) = (mute.clone(), deafen.clone());
            move || {
                let voice = Voice { window: 1, muted: mute.0.get(), deafened: deafen.0.get() };
                Some(Switches { voice, mute: Fake(mute.clone(), stuck).into(), deafen: Fake(deafen.clone(), stuck).into() })
            }
        };
        let now = || ((mute.0.get(), mute.1.get()), (deafen.0.get(), deafen.1.get()));
        assert!(set(at(false), Action::Mute, true) && set(at(false), Action::Mute, true));
        assert_eq!(now(), ((true, 1), (false, 0)));
        assert!(set(at(false), Action::Deafen, true));
        assert_eq!(now(), ((true, 1), (true, 1)));
        assert!(set(at(false), Action::Mute, false));
        assert_eq!(now(), ((false, 2), (true, 1)));
        // One that does not move is reported, and used only once.
        assert!(!set(at(true), Action::Mute, true));
        assert_eq!(now(), ((false, 3), (true, 1)));
        assert!(!set(|| None, Action::Mute, true));
    }

    #[test]
    fn controls_are_used_without_giving_them_the_focus() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
            assert!(!automation().unwrap().AutoSetFocus().unwrap().as_bool());
        }
    }

    #[test]
    #[ignore = "looks at a running Discord without asking it for anything"]
    fn read_discord() {
        unsafe {
            let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        }
        let front = wins::foreground();
        let u = automation().unwrap();
        for w in wins::Lister::default().list().iter().filter(|w| is_client(&w.exe)) {
            let t = Instant::now();
            println!("minimized {}: {:?} in {:?}", w.minimized, find(&u, w.hwnd).map(|s| s.map(|e| state(&e).map(|s| s.1))), t.elapsed());
        }
        assert_eq!(wins::foreground(), front);
    }
}
