//! What is playing, from whichever app plays it.
use crate::image::{self, Pixels};
use crate::Post;
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::Arc;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Foundation::TypedEventHandler;
use windows::Media::Control::*;
use windows::Storage::Streams::*;

type Session = GlobalSystemMediaTransportControlsSession;
type Manager = GlobalSystemMediaTransportControlsSessionManager;

#[derive(Clone, Debug)]
pub struct Track {
    pub app: String,
    pub title: String,
    pub artist: String,
    pub cover: Option<Arc<Pixels>>,
    pub playing: bool,
    /// Seconds at the moment `at`.
    pub position: f64,
    pub duration: f64,
    pub at: Instant,
    pub can_next: bool,
    pub can_prev: bool,
    pub can_seek: bool,
    /// How many apps offer something to play.
    pub sources: usize,
}
impl Track {
    /// A video in a chat, say: it comes from nobody and leads nowhere. Windows takes it for a player like any other.
    pub fn is_clip(&self) -> bool {
        self.artist.is_empty() && !self.can_next && !self.can_prev
    }
    pub fn now(&self) -> f64 {
        let p = self.position + if self.playing { self.at.elapsed().as_secs_f64() } else { 0.0 };
        if self.duration > 0.0 {
            p.min(self.duration)
        } else {
            p
        }
    }
}
impl PartialEq for Track {
    fn eq(&self, o: &Self) -> bool {
        let same_cover = match (&self.cover, &o.cover) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (a, b) => a.is_none() && b.is_none(),
        };
        same_cover
            && (&self.app, &self.title, &self.artist, self.playing, self.duration, self.can_next, self.can_prev, self.can_seek, self.sources)
                == (&o.app, &o.title, &o.artist, o.playing, o.duration, o.can_next, o.can_prev, o.can_seek, o.sources)
            && (self.now() - o.now()).abs() < 1.5
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Cmd {
    /// Sessions came or went; look again.
    Sessions,
    /// Something about the current one changed.
    Changed,
    /// Title or cover changed.
    Song,
    Toggle,
    Next,
    Prev,
    Seek(f64),
    /// Follow the next app that has something to play.
    Other,
    Players,
    Preview(u64, Button),
    /// Follow this player from now on.
    Follow(u64),
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Button {
    Previous,
    Play,
    Pause,
    Next,
}

/// Window previews need only the transport state, even for players that are not current.
#[derive(Clone, Debug, PartialEq)]
pub struct Player {
    pub key: u64,
    pub app: String,
    pub title: String,
    pub artist: String,
    pub playing: bool,
    pub can_play_pause: bool,
    pub can_prev: bool,
    pub can_next: bool,
}

struct Transport {
    key: u64,
    app: String,
    session: Session,
    token: i64,
    named: i64,
}
impl Transport {
    fn new(key: u64, session: Session, tx: &Sender<Cmd>) -> Result<Self> {
        let app = session.SourceAppUserModelId()?.to_string();
        let (tx, song) = (tx.clone(), tx.clone());
        let token = session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| {
            let _ = tx.send(Cmd::Players);
            Ok(())
        }))?;
        let named = session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| {
            let _ = song.send(Cmd::Players);
            Ok(())
        }))?;
        Ok(Self { key, app, session, token, named })
    }

    fn state(&self) -> Result<Player> {
        let info = self.session.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        let said = self.session.TryGetMediaPropertiesAsync().and_then(|p| p.join());
        let text = |t: Result<HSTRING>| t.map(|t| t.to_string()).unwrap_or_default();
        Ok(Player {
            key: self.key,
            app: self.app.clone(),
            title: text(said.as_ref().map_err(|e| e.clone()).and_then(|p| p.Title())),
            artist: text(said.as_ref().map_err(|e| e.clone()).and_then(|p| p.Artist())),
            playing,
            can_play_pause: c.IsPlayPauseToggleEnabled()? || if playing { c.IsPauseEnabled()? } else { c.IsPlayEnabled()? },
            can_prev: c.IsPreviousEnabled()?,
            can_next: c.IsNextEnabled()?,
        })
    }

    fn press(&self, button: Button) -> Result<()> {
        let s = &self.session;
        let info = s.GetPlaybackInfo()?;
        let c = info.Controls()?;
        let playing = info.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
        match button {
            Button::Previous if c.IsPreviousEnabled()? => {
                s.TrySkipPreviousAsync()?;
            }
            Button::Next if c.IsNextEnabled()? => {
                s.TrySkipNextAsync()?;
            }
            Button::Pause if playing && c.IsPauseEnabled()? => {
                s.TryPauseAsync()?;
            }
            Button::Play if !playing && c.IsPlayEnabled()? => {
                s.TryPlayAsync()?;
            }
            Button::Play | Button::Pause if playing == (button == Button::Pause) && c.IsPlayPauseToggleEnabled()? => {
                s.TryTogglePlayPauseAsync()?;
            }
            _ => {}
        }
        Ok(())
    }
}
impl Drop for Transport {
    fn drop(&mut self) {
        let _ = self.session.RemovePlaybackInfoChanged(self.token);
        let _ = self.session.RemoveMediaPropertiesChanged(self.named);
    }
}

const TICKS: f64 = 1e7;
/// How long a player may take to go where it was sent. Until then it still tells the old place.
const SEEKS: Duration = Duration::from_millis(1500);

fn cover(r: &IRandomAccessStreamReference) -> Option<Pixels> {
    let s = r.OpenReadAsync().ok()?.join().ok()?;
    let n = s.Size().ok()?;
    if n == 0 || n > 20_000_000 {
        return None;
    }
    let rd = DataReader::CreateDataReader(&s.GetInputStreamAt(0).ok()?).ok()?;
    rd.LoadAsync(n as u32).ok()?.join().ok()?;
    let mut b = vec![0u8; n as usize];
    rd.ReadBytes(&mut b).ok()?;
    image::decode(&b, 400).ok()
}

struct Watch {
    session: Session,
    tokens: [i64; 3],
}
impl Watch {
    fn new(session: Session, tx: &Sender<Cmd>) -> Result<Watch> {
        let send = |c: Cmd| {
            let tx = tx.clone();
            move || {
                let _ = tx.send(c);
                Ok(())
            }
        };
        let (a, b, c) = (send(Cmd::Song), send(Cmd::Changed), send(Cmd::Changed));
        let tokens = [
            session.MediaPropertiesChanged(&TypedEventHandler::new(move |_, _| a()))?,
            session.PlaybackInfoChanged(&TypedEventHandler::new(move |_, _| b()))?,
            session.TimelinePropertiesChanged(&TypedEventHandler::new(move |_, _| c()))?,
        ];
        Ok(Watch { session, tokens })
    }
}
impl Drop for Watch {
    fn drop(&mut self) {
        let _ = self.session.RemoveMediaPropertiesChanged(self.tokens[0]);
        let _ = self.session.RemovePlaybackInfoChanged(self.tokens[1]);
        let _ = self.session.RemoveTimelinePropertiesChanged(self.tokens[2]);
    }
}

fn read(s: &Session, song: &(String, String, Option<Arc<Pixels>>), sources: usize) -> Result<Track> {
    let i = s.GetPlaybackInfo()?;
    let c = i.Controls()?;
    let t = s.GetTimelineProperties()?;
    let playing = i.PlaybackStatus()? == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing;
    let end = t.EndTime()?.Duration as f64 / TICKS - t.StartTime()?.Duration as f64 / TICKS;
    // The position is as old as its timestamp says.
    let stamp = t.LastUpdatedTime()?.UniversalTime as f64 / TICKS - 11_644_473_600.0;
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0.0, |d| d.as_secs_f64());
    let age = if playing && stamp > 1e9 { (now - stamp).clamp(0.0, 6.0 * 3600.0) } else { 0.0 };
    Ok(Track {
        app: s.SourceAppUserModelId()?.to_string(),
        title: song.0.clone(),
        artist: song.1.clone(),
        cover: song.2.clone(),
        playing,
        position: ((t.Position()?.Duration - t.StartTime()?.Duration) as f64 / TICKS + age).max(0.0),
        duration: end.max(0.0),
        at: Instant::now(),
        can_next: c.IsNextEnabled()?,
        can_prev: c.IsPreviousEnabled()?,
        can_seek: c.IsPlaybackPositionEnabled()? && end > 0.0,
        sources,
    })
}

/// When the player last told its place.
fn told(s: &Session) -> i64 {
    s.GetTimelineProperties().and_then(|t| t.LastUpdatedTime()).map_or(0, |t| t.UniversalTime)
}

/// A jump, until the player tells its new place itself.
struct Jump {
    title: String,
    since: Instant,
    /// What `told` gave before.
    told: i64,
    /// Where the song is by our own count, and when that was.
    place: f64,
    at: Instant,
}
impl Jump {
    fn waits(&self, title: &str, told: i64) -> bool {
        self.title == title && (self.since.elapsed() < SEEKS || self.told == told)
    }
    /// Keep the place the song was sent to, as long as the player still tells the old one. `played` is whether it ran since the last look.
    fn settle(&mut self, t: &mut Track, played: bool) {
        self.place += if played { self.at.elapsed().as_secs_f64() } else { 0.0 };
        self.at = Instant::now();
        if (t.now() - self.place).abs() > 1.5 {
            (t.position, t.at) = (self.place, self.at);
        }
    }
}

/// Like `Track::is_clip`, for one that is not followed yet.
fn is_clip(s: &Session) -> bool {
    let leads = || s.GetPlaybackInfo()?.Controls().and_then(|c| Ok(c.IsNextEnabled()? || c.IsPreviousEnabled()?));
    let artist = || s.TryGetMediaPropertiesAsync()?.join()?.Artist();
    !leads().unwrap_or(false) && artist().is_ok_and(|a: windows::core::HSTRING| a.is_empty())
}

pub fn start(post: Post<Option<Track>>, post_players: Post<Vec<Player>>) -> Sender<Cmd> {
    let (tx, rx) = channel();
    let own = tx.clone();
    crate::util::thread("media", move || {
        let Ok(m) = Manager::RequestAsync().and_then(|a| a.join()) else { return };
        let send = own.clone();
        let _ = m.CurrentSessionChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let send = own.clone();
        let _ = m.SessionsChanged(&TypedEventHandler::new(move |_, _| {
            let _ = send.send(Cmd::Sessions);
            Ok(())
        }));
        let mut watch: Option<Watch> = None;
        let mut picked: Option<String> = None;
        let mut song = (String::new(), String::new(), None);
        let mut last: Option<Track> = None;
        let mut cmd = Cmd::Sessions;
        let mut sought: Option<Jump> = None;
        let mut transports = Vec::new();
        let mut players = Vec::new();
        let mut sequence = 0;
        let mut all: Vec<Session> = vec![];
        loop {
            if cmd == Cmd::Sessions {
                all = m.GetSessions().map(|v| v.into_iter().collect()).unwrap_or_default();
                // A stale preview click must never control a replacement session.
                transports = all
                    .iter()
                    .filter_map(|s| {
                        sequence += 1;
                        Transport::new(sequence, s.clone(), &own).ok()
                    })
                    .collect();
            }
            if let Cmd::Preview(key, button) = cmd {
                if let Some(p) = transports.iter().find(|p| p.key == key) {
                    let _ = p.press(button);
                }
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Players) {
                let next: Vec<_> = transports.iter().filter_map(|p| p.state().ok()).collect();
                if players != next {
                    players = next;
                    post_players(players.clone());
                }
            }
            let name = |s: &Session| s.SourceAppUserModelId().map(|h| h.to_string()).unwrap_or_default();
            if cmd == Cmd::Other && all.len() > 1 {
                let at = watch.as_ref().and_then(|w| all.iter().position(|s| name(s) == name(&w.session))).unwrap_or(0);
                picked = Some(name(&all[(at + 1) % all.len()]));
            }
            if let Cmd::Follow(key) = cmd {
                picked = transports.iter().find(|p| p.key == key).map(|p| p.app.clone()).or(picked);
            }
            if matches!(cmd, Cmd::Sessions | Cmd::Other | Cmd::Players | Cmd::Follow(_)) || watch.is_none() {
                let chosen = picked.as_ref().and_then(|p| all.iter().find(|s| name(s) == *p).cloned()).or_else(|| {
                    // Music that is paused comes before a clip that was just played somewhere.
                    let now = m.GetCurrentSession().ok()?;
                    let playing = now.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|s| s == GlobalSystemMediaTransportControlsSessionPlaybackStatus::Playing);
                    let music = if !playing && is_clip(&now) { all.iter().find(|s| !is_clip(s)).cloned() } else { None };
                    Some(music.unwrap_or(now))
                });
                let same = matches!((&watch, &chosen), (Some(w), Some(c)) if w.session == *c);
                if !same {
                    watch = chosen.and_then(|c| Watch::new(c, &own).ok());
                    cmd = Cmd::Song;
                }
            }
            if let Some(w) = &watch {
                let s = &w.session;
                let _ = match cmd {
                    Cmd::Toggle => s.TryTogglePlayPauseAsync().map(|_| ()),
                    Cmd::Next => s.TrySkipNextAsync().map(|_| ()),
                    Cmd::Prev => s.TrySkipPreviousAsync().map(|_| ()),
                    Cmd::Seek(t) => {
                        let now = Instant::now();
                        sought = Some(Jump { title: song.0.clone(), since: now, told: told(s), place: t, at: now });
                        let start = s.GetTimelineProperties().and_then(|p| p.StartTime()).map_or(0, |d| d.Duration);
                        s.TryChangePlaybackPositionAsync((t * TICKS) as i64 + start).map(|_| ())
                    }
                    _ => Ok(()),
                };
                if cmd == Cmd::Song {
                    if let Ok(p) = s.TryGetMediaPropertiesAsync().and_then(|a| a.join()) {
                        let title = p.Title().map(|t| t.to_string()).unwrap_or_default();
                        let artist = p.Artist().map(|t| t.to_string()).unwrap_or_default();
                        let new = p.Thumbnail().ok().and_then(|t| cover(&t));
                        // Keep the same picture object when nothing changed, so nothing is redrawn.
                        let keep = song.0 == title && song.1 == artist && song.2.as_deref() == new.as_ref();
                        if !keep {
                            song = (title, artist, new.map(Arc::new));
                        }
                    }
                }
            } else {
                song = Default::default();
            }
            let mut now = watch.as_ref().and_then(|w| read(&w.session, &song, all.len()).ok()).filter(|t| !t.title.is_empty());
            sought = sought.filter(|j| watch.as_ref().is_some_and(|w| j.waits(&song.0, told(&w.session))));
            if let (Some(t), Some(j)) = (&mut now, &mut sought) {
                j.settle(t, last.as_ref().is_some_and(|l| l.playing));
            }
            // Once it is over there is nothing to come back to.
            let now = now.filter(|t| t.playing || !t.is_clip() || picked.as_ref() == Some(&t.app));
            if now != last {
                last = now.clone();
                post(now);
            }
            // After a jump, look again: the player may not have gone there at all.
            let next = match &sought {
                Some(j) if j.since.elapsed() < SEEKS => rx.recv_timeout(SEEKS.saturating_sub(j.since.elapsed())),
                _ => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            cmd = match next {
                Ok(c) => c,
                Err(RecvTimeoutError::Timeout) => Cmd::Changed,
                Err(RecvTimeoutError::Disconnected) => break,
            };
            // Players announce every change several times over.
            while cmd == Cmd::Changed {
                match rx.try_recv() {
                    Ok(c) => cmd = c,
                    Err(_) => break,
                }
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_jump_does_not_snap_back() {
        let track = |position| Track {
            app: "Player".into(),
            title: "Song".into(),
            artist: String::new(),
            cover: None,
            playing: false,
            position,
            duration: 200.0,
            at: Instant::now(),
            can_next: true,
            can_prev: true,
            can_seek: true,
            sources: 1,
        };
        let now = Instant::now();
        let long_ago = now.checked_sub(SEEKS * 2).unwrap();
        let mut jump = Jump { title: "Song".into(), since: now, told: 7, place: 30.0, at: now };
        let mut old = track(150.0);
        jump.settle(&mut old, false);
        assert_eq!(old.now(), 30.0);
        // What the player says itself is more exact.
        let mut there = track(30.4);
        jump.settle(&mut there, false);
        assert_eq!(there.now(), 30.4);
        // Time that was played counts, also when the song is paused by now.
        jump.at = long_ago;
        let mut paused = track(150.0);
        jump.settle(&mut paused, true);
        assert!((paused.now() - 33.0).abs() < 0.5);
        // A slow player is waited for until it tells something new.
        assert!(jump.waits("Song", 8) && !jump.waits("Another", 7));
        jump.since = long_ago;
        assert!(jump.waits("Song", 7) && !jump.waits("Song", 8));
    }

    /// Needs a player that shows "Essai curseur". It touches no other one.
    #[test]
    #[ignore]
    fn a_real_player_goes_there() {
        let (out, seen) = channel();
        let tx = start(Arc::new(move |t| drop(out.send(t))), Arc::new(|_| {}));
        let wait = Duration::from_secs(1);
        for _ in 0..8 {
            match seen.recv_timeout(wait) {
                Ok(Some(t)) if t.title == "Essai curseur" => {
                    println!("before {:.1} of {:.1}, can_seek {}", t.now(), t.duration, t.can_seek);
                    for to in [120.0, 15.0] {
                        tx.send(Cmd::Seek(to)).unwrap();
                        let end = Instant::now() + Duration::from_secs(4);
                        while let Ok(x) = seen.recv_timeout(end.saturating_duration_since(Instant::now())) {
                            println!("to {to}: {:?}", x.map(|t| (t.title.clone(), t.now())));
                        }
                    }
                    return;
                }
                _ => tx.send(Cmd::Other).unwrap(),
            }
        }
        panic!("no such player");
    }
    #[test]
    fn a_clip_comes_from_nobody_and_leads_nowhere() {
        let track = |artist: &str, can_next: bool| Track {
            app: "x".into(),
            title: "x".into(),
            artist: artist.into(),
            cover: None,
            playing: false,
            position: 0.0,
            duration: 0.0,
            at: Instant::now(),
            can_next,
            can_prev: false,
            can_seek: false,
            sources: 1,
        };
        assert!(track("", false).is_clip());
        assert!(!track("Somebody", false).is_clip(), "a radio station has no next");
        assert!(!track("", true).is_clip(), "a file in a playlist can have no artist");
    }
}
