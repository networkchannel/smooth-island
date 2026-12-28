//! Battery, power modes and plans, screen brightness.
use crate::Post;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::OnceLock;
use windows::core::*;
use windows::Win32::Devices::Display::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::HMONITOR;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::LibraryLoader::*;
use windows::Win32::System::Power::*;
use windows::Win32::System::SystemServices::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
    pub plugged: bool,
    pub saver: bool,
    pub minutes: Option<u32>,
}
pub fn battery() -> Option<Battery> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    // 128: no battery; 255: unknown.
    (s.BatteryFlag & 128 == 0 && s.BatteryFlag != 255 && s.BatteryLifePercent <= 100).then_some(Battery {
        percent: s.BatteryLifePercent,
        charging: s.BatteryFlag & 8 != 0,
        plugged: s.ACLineStatus == 1,
        saver: s.SystemStatusFlag == 1,
        minutes: (s.BatteryLifeTime != u32::MAX).then_some(s.BatteryLifeTime / 60),
    })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Efficiency,
    Balanced,
    Performance,
}
const EFFICIENCY: GUID = GUID::from_u128(0x961cc777_2547_4f9d_8174_7d86181b8a7a);
const BETTER: GUID = GUID::from_u128(0x3af9b8d9_7c97_431d_ad78_34a8bfea439f);
const BEST: GUID = GUID::from_u128(0xded574b5_45a0_4f42_8737_46345c09c238);

fn powrprof(name: PCSTR) -> Option<unsafe extern "system" fn() -> isize> {
    static DLL: OnceLock<Option<isize>> = OnceLock::new();
    let h = (*DLL.get_or_init(|| unsafe { LoadLibraryExW(w!("powrprof.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32).ok().map(|h| h.0 as isize) }))?;
    unsafe { GetProcAddress(HMODULE(h as _), name) }
}
/// What Windows keeps the power mode with. It has one for the mains and one for the battery, and what is in effect may be
/// yet another, so what the user chose is asked for. Older versions only know the last one.
type Read = unsafe extern "system" fn(*mut GUID) -> u32;
type Write = unsafe extern "system" fn(*const GUID) -> u32;
struct ModeApi {
    read: Read,
    write: Write,
}
impl ModeApi {
    fn current(mains: bool) -> Option<Self> {
        let pair = |get, set| unsafe {
            Some(Self {
                read: std::mem::transmute::<unsafe extern "system" fn() -> isize, Read>(powrprof(get)?),
                write: std::mem::transmute::<unsafe extern "system" fn() -> isize, Write>(powrprof(set)?),
            })
        };
        let chosen = if mains {
            pair(s!("PowerGetUserConfiguredACPowerMode"), s!("PowerSetUserConfiguredACPowerMode"))
        } else {
            pair(s!("PowerGetUserConfiguredDCPowerMode"), s!("PowerSetUserConfiguredDCPowerMode"))
        };
        chosen.or_else(|| pair(s!("PowerGetEffectiveOverlayScheme"), s!("PowerSetActiveOverlayScheme")))
    }
    fn get(&self) -> Option<Mode> {
        let mut g = GUID::zeroed();
        (unsafe { (self.read)(&mut g) } == 0).then_some(match g {
            EFFICIENCY => Mode::Efficiency,
            BEST | BETTER => Mode::Performance,
            _ => Mode::Balanced,
        })
    }
    fn set(&self, m: Mode) -> bool {
        let g = match m {
            Mode::Efficiency => EFFICIENCY,
            Mode::Balanced => GUID::zeroed(),
            Mode::Performance => BEST,
        };
        unsafe { (self.write)(&g) == 0 }
    }
}
fn on_mains() -> bool {
    ac_plugged() != Some(false)
}
fn active_scheme() -> Option<GUID> {
    unsafe {
        let mut p = std::ptr::null_mut();
        if PowerGetActiveScheme(None, &mut p).is_err() || p.is_null() {
            return None;
        }
        let id = *p;
        let _ = LocalFree(Some(HLOCAL(p as _)));
        Some(id)
    }
}
/// What a plan is made for, whatever it is called. Only a balanced one leaves the choice to the mode.
fn made_for(g: GUID) -> Mode {
    match g {
        GUID_MIN_POWER_SAVINGS => Mode::Performance,
        GUID_MAX_POWER_SAVINGS => Mode::Efficiency,
        GUID_TYPICAL_POWER_SAVINGS => Mode::Balanced,
        // Those of a maker or of one's own say which of the three they come from.
        _ => match value(g, NO_SUBGROUP_GUID, GUID_POWERSCHEME_PERSONALITY, true) {
            Some(0) => Mode::Efficiency,
            Some(1) => Mode::Performance,
            _ => Mode::Balanced,
        },
    }
}
/// The slider in Windows' power settings, or what the plan is made for if that leaves no choice.
pub fn mode() -> Option<Mode> {
    match made_for(active_scheme()?) {
        Mode::Balanced => ModeApi::current(on_mains())?.get(),
        fixed => Some(fixed),
    }
}
fn set_mode(m: Mode) {
    let Some(now) = active_scheme().map(made_for) else { return };
    if now == m && m != Mode::Balanced {
        return;
    }
    if now != Mode::Balanced {
        // Such a plan ignores the mode, so it has to make room for the balanced one.
        set_plan(GUID_TYPICAL_POWER_SAVINGS.to_u128());
    }
    if let Some(api) = ModeApi::current(on_mains()) {
        api.set(m);
    }
}

/// One number of a plan, for the mains or for the battery.
fn value(plan: GUID, group: GUID, what: GUID, mains: bool) -> Option<u32> {
    let mut v = 0;
    unsafe {
        let read = if mains { PowerReadACValueIndex(None, Some(&plan), Some(&group), Some(&what), &mut v).0 } else { PowerReadDCValueIndex(None, Some(&plan), Some(&group), Some(&what), &mut v) };
        (read == 0).then_some(v)
    }
}
/// After how many minutes without anybody there something rests; 0 for never.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Rests {
    pub screen: u32,
    pub sleep: u32,
}
const SCREEN: (GUID, GUID) = (GUID_VIDEO_SUBGROUP, GUID_VIDEO_POWERDOWN_TIMEOUT);
const SLEEP: (GUID, GUID) = (GUID_SLEEP_SUBGROUP, GUID_STANDBY_TIMEOUT);
pub fn rests() -> Option<Rests> {
    let (plan, mains) = (active_scheme()?, on_mains());
    let minutes = |(group, what)| value(plan, group, what, mains).map(|s| s.div_ceil(60));
    Some(Rests { screen: minutes(SCREEN)?, sleep: minutes(SLEEP)? })
}
fn set_rest((group, what): (GUID, GUID), minutes: u32) {
    let Some(plan) = active_scheme() else { return };
    unsafe {
        if on_mains() {
            let _ = PowerWriteACValueIndex(None, &plan, Some(&group), Some(&what), minutes * 60);
        } else {
            let _ = PowerWriteDCValueIndex(None, &plan, Some(&group), Some(&what), minutes * 60);
        }
        // It counts once the plan is chosen again.
        let _ = PowerSetActiveScheme(None, Some(&plan));
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub id: u128,
    pub name: String,
    pub active: bool,
}
pub fn plans() -> Vec<Plan> {
    unsafe {
        let active = active_scheme().unwrap_or_default();
        let mut out = vec![];
        for i in 0.. {
            let (mut g, mut n) = (GUID::zeroed(), 16u32);
            if PowerEnumerate(None, None, None, ACCESS_SCHEME, i, Some(&mut g as *mut _ as _), &mut n).is_err() {
                break;
            }
            let (mut b, mut n) = ([0u16; 256], 512u32);
            if PowerReadFriendlyName(None, Some(&g), None, None, Some(b.as_mut_ptr() as _), &mut n).is_ok() {
                out.push(Plan { id: g.to_u128(), name: crate::util::text(&b), active: g == active });
            }
        }
        out
    }
}
fn set_plan(id: u128) {
    let _ = unsafe { PowerSetActiveScheme(None, Some(&GUID::from_u128(id))) };
}

#[derive(Clone, Copy, Debug)]
pub enum Pick {
    Refresh,
    Mode(Mode),
    Plan(u128),
    /// Minutes until the screen goes dark, and until the computer sleeps.
    Screen(u32),
    Sleep(u32),
}
/// All of it at once.
pub type Schemes = (Option<Mode>, Vec<Plan>, Option<Rests>);
/// Sets and tells the mode and the plans away from the interface: Windows takes a third of a second to say which mode is on.
pub fn schemes(post: Post<Schemes>) -> Sender<Pick> {
    let (tx, rx) = channel::<Pick>();
    crate::util::thread("schemes", move || {
        let mut next = rx.recv().ok();
        while let Some(first) = next {
            for p in std::iter::once(first).chain(rx.try_iter()) {
                match p {
                    Pick::Refresh => {}
                    Pick::Mode(m) => set_mode(m),
                    Pick::Plan(id) => set_plan(id),
                    Pick::Screen(m) => set_rest(SCREEN, m),
                    Pick::Sleep(m) => set_rest(SLEEP, m),
                }
            }
            let now = (mode(), plans(), rests());
            // What was picked meanwhile makes this answer an old one.
            next = rx.try_recv().ok();
            if next.is_none() {
                post(now);
                next = rx.recv().ok();
            }
        }
    });
    tx
}

/// One screen whose brightness can be changed, 0–1.
#[derive(Clone, Debug, PartialEq)]
pub struct Screen {
    pub monitor: isize,
    pub level: f32,
}
#[derive(Clone, Copy, Debug)]
pub enum Cmd {
    Refresh,
    Set(isize, f32),
}

const QUERY: u32 = 0x23_0498;
const SET: u32 = 0x23_049C;
fn ac_plugged() -> Option<bool> {
    let mut s = SYSTEM_POWER_STATUS::default();
    unsafe { GetSystemPowerStatus(&mut s).ok()? };
    match s.ACLineStatus {
        0 => Some(false),
        1 => Some(true),
        _ => None,
    }
}
fn panel_level(b: [u8; 3], plugged: Option<bool>) -> f32 {
    let raw = match b[0] {
        1 => b[1],
        2 => b[2],
        _ => {
            if plugged == Some(false) {
                b[2]
            } else {
                b[1]
            }
        }
    };
    raw.min(100) as f32 / 100.0
}
/// The laptop's own panel.
fn panel(set: Option<f32>) -> Option<f32> {
    unsafe {
        let h = CreateFileW(w!(r"\\.\LCD"), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let mut n = 0u32;
        let r = if let Some(v) = set {
            let v = v.clamp(0.0, 1.0);
            let p = (v * 100.0).round() as u8;
            let b = [3u8, p, p];
            DeviceIoControl(h, SET, Some(b.as_ptr() as _), 3, None, 0, Some(&mut n), None).ok().map(|_| v)
        } else {
            let mut b = [0u8; 3];
            DeviceIoControl(h, QUERY, None, 0, Some(b.as_mut_ptr() as _), 3, Some(&mut n), None).ok().filter(|_| n == 3).map(|_| panel_level(b, ac_plugged()))
        };
        let _ = CloseHandle(h);
        r
    }
}
/// A monitor on a cable, through DDC/CI. Each call takes tens of milliseconds.
fn external(m: isize, set: Option<f32>) -> Option<f32> {
    unsafe {
        let m = HMONITOR(m as _);
        let mut n = 0;
        GetNumberOfPhysicalMonitorsFromHMONITOR(m, &mut n).ok()?;
        let mut v = vec![PHYSICAL_MONITOR::default(); n as usize];
        GetPhysicalMonitorsFromHMONITOR(m, &mut v).ok()?;
        let mut out = None;
        for p in &v {
            let h = p.hPhysicalMonitor;
            let (mut lo, mut now, mut hi) = (0, 0, 0);
            if GetMonitorBrightness(h, &mut lo, &mut now, &mut hi) != 0 && hi > lo {
                out = Some((now.saturating_sub(lo)) as f32 / (hi - lo) as f32);
                if let Some(x) = set {
                    SetMonitorBrightness(h, lo + ((hi - lo) as f32 * x).round() as u32);
                    out = set;
                }
            }
        }
        let _ = DestroyPhysicalMonitors(&v);
        out
    }
}

/// Is a screen wired into the computer itself, going by how Windows says it is connected?
fn built_in(t: DISPLAYCONFIG_VIDEO_OUTPUT_TECHNOLOGY) -> bool {
    [DISPLAYCONFIG_OUTPUT_TECHNOLOGY_INTERNAL, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_LVDS, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_DISPLAYPORT_EMBEDDED, DISPLAYCONFIG_OUTPUT_TECHNOLOGY_UDI_EMBEDDED].contains(&t)
}
/// The names (`\\.\DISPLAY1`) of the screens in use that are built in. `None` when Windows does not say.
fn built_in_names() -> Option<Vec<String>> {
    unsafe {
        let (mut np, mut nm) = (0, 0);
        GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut np, &mut nm).ok().ok()?;
        let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
        QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None).ok().ok()?;
        paths.truncate(np as usize);
        let own = own_paths(&paths, |t| built_in(t.outputTechnology), |t| make(&t.adapterId, t.id), built_in_makes);
        let mut out = vec![];
        for p in own {
            let mut n = DISPLAYCONFIG_SOURCE_DEVICE_NAME::default();
            n.header.r#type = DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME;
            n.header.size = size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32;
            n.header.adapterId = p.sourceInfo.adapterId;
            n.header.id = p.sourceInfo.id;
            if DisplayConfigGetDeviceInfo(&mut n.header) == 0 {
                out.push(crate::util::text(&n.viewGdiDeviceName));
            }
        }
        Some(out)
    }
}
/// Maker and product of a screen, as it says itself.
type Make = (u16, u16);
/// The paths that lead to the laptop's own panel. When its fast graphics card alone drives that, as a switch in the
/// settings of many gaming laptops does, Windows takes it for a screen on a cable. It still is of the same make as the
/// panel the other card knows.
fn own_paths(
    paths: &[DISPLAYCONFIG_PATH_INFO],
    wired_in: impl Fn(&DISPLAYCONFIG_PATH_TARGET_INFO) -> bool,
    make: impl Fn(&DISPLAYCONFIG_PATH_TARGET_INFO) -> Option<Make>,
    known: impl FnOnce() -> Vec<Make>,
) -> Vec<DISPLAYCONFIG_PATH_INFO> {
    let own: Vec<_> = paths.iter().filter(|p| wired_in(&p.targetInfo)).copied().collect();
    if !own.is_empty() {
        return own;
    }
    let known = known();
    paths.iter().filter(|p| make(&p.targetInfo).is_some_and(|m| known.contains(&m))).copied().collect()
}
fn make(adapter: &LUID, id: u32) -> Option<Make> {
    let header = DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_GET_TARGET_NAME, size: size_of::<DISPLAYCONFIG_TARGET_DEVICE_NAME>() as u32, adapterId: *adapter, id };
    let mut n = DISPLAYCONFIG_TARGET_DEVICE_NAME { header, ..Default::default() };
    (unsafe { DisplayConfigGetDeviceInfo(&mut n.header) } == 0 && n.edidManufactureId != 0).then_some((n.edidManufactureId, n.edidProductCodeId))
}
/// What the panels are that are built in, also those that show nothing right now.
fn built_in_makes() -> Vec<Make> {
    unsafe {
        let (mut np, mut nm) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ALL_PATHS, &mut np, &mut nm) != ERROR_SUCCESS {
            return vec![];
        }
        let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); np as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); nm as usize]);
        if QueryDisplayConfig(QDC_ALL_PATHS, &mut np, paths.as_mut_ptr(), &mut nm, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return vec![];
        }
        paths.truncate(np as usize);
        let mut targets: Vec<_> = paths.iter().map(|p| p.targetInfo).filter(|t| built_in(t.outputTechnology)).map(|t| (t.adapterId, t.id)).collect();
        targets.sort_by_key(|t| (t.0.HighPart, t.0.LowPart, t.1));
        targets.dedup();
        targets.iter().filter_map(|t| make(&t.0, t.1)).collect()
    }
}
/// The monitor that is the laptop's own panel. It need not be the main one: with a big screen on the desk it seldom is.
fn own_panel(all: &[crate::util::Monitor], names: Option<&[String]>) -> Option<isize> {
    match names {
        Some(n) => all.iter().find(|m| n.contains(&m.name)).map(|m| m.id),
        None => all.iter().find(|m| m.primary || all.len() == 1).map(|m| m.id),
    }
}

/// Windows counts the brightness of ordinary content on an HDR screen in thousandths of 80 nits.
/// Its own slider has a hundred steps, from 80 to 480 nits.
const DIMMEST: u32 = 1000;
const STEP: u32 = 50;
fn level_of(white: u32) -> f32 {
    (white.saturating_sub(DIMMEST) as f32 / STEP as f32 / 100.0).min(1.0)
}
fn white_of(level: f32) -> u32 {
    DIMMEST + STEP * (level.clamp(0.0, 1.0) * 100.0).round() as u32
}

/// `DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO_2`, which tells HDR from a wide range of colours.
#[repr(C)]
struct ColorInfo {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    flags: u32,
    encoding: u32,
    bits: u32,
    mode: u32,
}
#[repr(C)]
struct SetWhite {
    header: DISPLAYCONFIG_DEVICE_INFO_HEADER,
    white: u32,
    last: u8,
}
const COLOR_INFO: i32 = 15;
const HDR: u32 = 2;
/// Not documented, though Twinkle Tray uses it too. So the answer is always checked.
const SET_WHITE: i32 = 0xFFFF_FFEE_u32 as i32;
static REFUSED: AtomicBool = AtomicBool::new(false);

fn header<T>(kind: i32, t: &DISPLAYCONFIG_PATH_TARGET_INFO) -> DISPLAYCONFIG_DEVICE_INFO_HEADER {
    DISPLAYCONFIG_DEVICE_INFO_HEADER { r#type: DISPLAYCONFIG_DEVICE_INFO_TYPE(kind), size: size_of::<T>() as u32, adapterId: t.adapterId, id: t.id }
}
/// Whether a target shows HDR right now. Versions of Windows without the newer question only know "advanced colour".
fn shows_hdr(t: &DISPLAYCONFIG_PATH_TARGET_INFO) -> bool {
    unsafe {
        let mut c = ColorInfo { header: header::<ColorInfo>(COLOR_INFO, t), flags: 0, encoding: 0, bits: 0, mode: 0 };
        if DisplayConfigGetDeviceInfo(&mut c.header) == 0 {
            return c.mode == HDR;
        }
        let kind = DISPLAYCONFIG_DEVICE_INFO_GET_ADVANCED_COLOR_INFO.0;
        let mut c = DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO { header: header::<DISPLAYCONFIG_GET_ADVANCED_COLOR_INFO>(kind, t), ..Default::default() };
        DisplayConfigGetDeviceInfo(&mut c.header) == 0 && c.Anonymous.value & 2 != 0
    }
}
/// The targets behind a screen on a cable that shows HDR; more than one when it is duplicated.
fn hdr_targets(m: isize) -> Vec<DISPLAYCONFIG_PATH_TARGET_INFO> {
    let Some(screen) = crate::util::monitors().into_iter().find(|s| s.id == m) else { return vec![] };
    unsafe {
        let (mut n, mut k) = (0, 0);
        if GetDisplayConfigBufferSizes(QDC_ONLY_ACTIVE_PATHS, &mut n, &mut k) != ERROR_SUCCESS {
            return vec![];
        }
        let (mut paths, mut modes) = (vec![DISPLAYCONFIG_PATH_INFO::default(); n as usize], vec![DISPLAYCONFIG_MODE_INFO::default(); k as usize]);
        if QueryDisplayConfig(QDC_ONLY_ACTIVE_PATHS, &mut n, paths.as_mut_ptr(), &mut k, modes.as_mut_ptr(), None) != ERROR_SUCCESS {
            return vec![];
        }
        paths.truncate(n as usize);
        let here = |p: &DISPLAYCONFIG_PATH_INFO| {
            let header = DISPLAYCONFIG_DEVICE_INFO_HEADER {
                r#type: DISPLAYCONFIG_DEVICE_INFO_GET_SOURCE_NAME,
                size: size_of::<DISPLAYCONFIG_SOURCE_DEVICE_NAME>() as u32,
                adapterId: p.sourceInfo.adapterId,
                id: p.sourceInfo.id,
            };
            let mut s = DISPLAYCONFIG_SOURCE_DEVICE_NAME { header, ..Default::default() };
            DisplayConfigGetDeviceInfo(&mut s.header) == 0 && crate::util::text(&s.viewGdiDeviceName) == screen.name
        };
        // The panel of a laptop keeps its own brightness, with HDR too.
        paths.iter().filter(|p| here(p)).map(|p| p.targetInfo).filter(|t| !built_in(t.outputTechnology) && shows_hdr(t)).collect()
    }
}
/// A screen that shows HDR. Some of them take a brightness over the cable and then do nothing with it, so
/// this is the one Windows has for ordinary content, as in Settings → Display → HDR.
fn hdr(m: isize, set: Option<f32>) -> Option<f32> {
    if REFUSED.load(Ordering::Relaxed) {
        return None;
    }
    let mut out = None;
    for t in hdr_targets(m) {
        unsafe {
            if let Some(v) = set {
                let s = SetWhite { header: header::<SetWhite>(SET_WHITE, &t), white: white_of(v), last: 1 };
                if DisplayConfigSetDeviceInfo(&s.header) != 0 {
                    REFUSED.store(true, Ordering::Relaxed);
                    return None;
                }
                out = set;
            } else {
                let kind = DISPLAYCONFIG_DEVICE_INFO_GET_SDR_WHITE_LEVEL.0;
                let mut w = DISPLAYCONFIG_SDR_WHITE_LEVEL { header: header::<DISPLAYCONFIG_SDR_WHITE_LEVEL>(kind, &t), ..Default::default() };
                if DisplayConfigGetDeviceInfo(&mut w.header) == 0 {
                    out = Some(level_of(w.SDRWhiteLevel));
                }
            }
        }
    }
    out
}

/// The laptop panel is asked as such first; everything else only by way of its own cable, never by way of the panel.
fn level(m: isize, own: Option<isize>, set: Option<f32>) -> Option<f32> {
    (own == Some(m)).then(|| panel(set)).flatten().or_else(|| hdr(m, set)).or_else(|| external(m, set))
}

pub fn brightness(post: Post<Vec<Screen>>) -> Sender<Cmd> {
    let (tx, rx) = channel::<Cmd>();
    crate::util::thread("brightness", move || {
        let mut screens: Vec<Screen> = vec![];
        let own = |all: &[crate::util::Monitor]| own_panel(all, built_in_names().as_deref());
        while let Ok(first) = rx.recv() {
            // A dragged slider sends many values; only the last one for each screen matters.
            let (mut look, mut set) = (false, vec![]);
            for c in std::iter::once(first).chain(rx.try_iter()) {
                match c {
                    Cmd::Refresh => look = true,
                    Cmd::Set(m, v) => {
                        set.retain(|s: &(isize, f32)| s.0 != m);
                        set.push((m, v.clamp(0.0, 1.0)));
                    }
                }
            }
            let mine = if set.is_empty() { None } else { own(&crate::util::monitors()) };
            for (m, v) in set {
                if level(m, mine, Some(v)).is_some() {
                    if let Some(s) = screens.iter_mut().find(|s| s.monitor == m) {
                        s.level = v;
                    }
                }
            }
            if look {
                let all = crate::util::monitors();
                let mine = own(&all);
                screens = all.iter().filter_map(|m| level(m.id, mine, None).map(|level| Screen { monitor: m.id, level })).collect();
                post(screens.clone());
            }
        }
    });
    tx
}

#[cfg(test)]
mod tests {
    use super::*;
    fn screen(id: isize, name: &str, primary: bool) -> crate::util::Monitor {
        crate::util::Monitor { id, name: name.into(), x: 0, y: 0, w: 1920, h: 1200, scale: 1.0, primary }
    }
    #[test]
    fn the_laptop_panel_need_not_be_the_main_screen() {
        let desk = [screen(1, "D2", true), screen(2, "D1", false)];
        assert_eq!(own_panel(&desk, Some(&["D1".to_string()])), Some(2));
        assert_eq!(own_panel(&desk, Some(&[])), None, "lid shut, or a desktop computer");
        assert_eq!(own_panel(&desk, None), Some(1));
        assert_eq!(own_panel(&desk[1..], None), Some(2));
    }
    #[test]
    fn a_panel_on_the_fast_card_is_known_by_its_make() {
        let path = |id| {
            let mut p = DISPLAYCONFIG_PATH_INFO::default();
            p.targetInfo.id = id;
            p
        };
        let all = [path(1), path(2)];
        let make = |t: &DISPLAYCONFIG_PATH_TARGET_INFO| (t.id == 2).then_some((7, 9)).or(Some((1, 1)));
        let found = |wired: u32, known: &[Make]| own_paths(&all, |t| t.id == wired, make, || known.to_vec()).iter().map(|p| p.targetInfo.id).collect::<Vec<_>>();
        assert_eq!(found(1, &[(7, 9)]), [1], "Windows says which one it is");
        assert_eq!(found(0, &[(7, 9)]), [2]);
        assert_eq!(found(0, &[(7, 8)]), [0u32; 0], "a screen on a cable, with the lid shut");
    }
    #[test]
    fn brightness_of_an_hdr_screen_is_that_of_the_windows_slider() {
        assert_eq!((level_of(1000), level_of(3500), level_of(6000)), (0.0, 0.5, 1.0));
        assert_eq!((white_of(0.0), white_of(0.5), white_of(1.0)), (1000, 3500, 6000));
        assert_eq!((level_of(0), level_of(9000), white_of(-1.0), white_of(2.0)), (0.0, 1.0, 1000, 6000));
        for n in 0..=100 {
            assert_eq!(white_of(level_of(1000 + 50 * n)), 1000 + 50 * n);
        }
    }
    #[test]
    fn panel_brightness_follows_policy_and_power_source() {
        assert_eq!((panel_level([1, 30, 70], Some(true)), panel_level([1, 30, 70], Some(false)), panel_level([1, 30, 70], None)), (0.3, 0.3, 0.3));
        assert_eq!((panel_level([2, 30, 70], Some(true)), panel_level([2, 30, 70], Some(false)), panel_level([2, 30, 70], None)), (0.7, 0.7, 0.7));
        assert_eq!((panel_level([3, 30, 70], Some(true)), panel_level([3, 30, 70], Some(false)), panel_level([3, 30, 70], None)), (0.3, 0.7, 0.3));
        assert_eq!((panel_level([1, 150, 20], Some(false)), panel_level([2, 20, 255], Some(true))), (1.0, 1.0));
        assert_eq!((panel_level([3, 200, 120], Some(true)), panel_level([3, 200, 120], Some(false)), panel_level([3, 200, 120], None)), (1.0, 1.0, 1.0));
    }
    #[test]
    fn structures_have_the_size_windows_expects() {
        assert_eq!((size_of::<ColorInfo>(), size_of::<SetWhite>()), (36, 28));
    }
}
