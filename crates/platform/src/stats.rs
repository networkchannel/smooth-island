//! Processor, graphics card, memory, disks, network traffic. Read only while something shows them.
use std::collections::HashMap;
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Dxgi::*;
use windows::Win32::NetworkManagement::IpHelper::*;
use windows::Win32::Storage::FileSystem::*;
use windows::Win32::System::Diagnostics::ToolHelp::*;
use windows::Win32::System::Ioctl::*;
use windows::Win32::System::Performance::*;
use windows::Win32::System::ProcessStatus::*;
use windows::Win32::System::SystemInformation::*;
use windows::Win32::System::Threading::*;
use windows::Win32::System::IO::DeviceIoControl;

#[derive(Clone, Debug, PartialEq, Default)]
pub struct Disk {
    pub letter: char,
    pub label: String,
    pub free: u64,
    pub total: u64,
    /// How much of the time the drive it is on was at work, 0–1.
    pub busy: f32,
}
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Stats {
    /// 0–1.
    pub cpu: f32,
    /// The busiest graphics card, 0–1. `None` when Windows does not say.
    pub gpu: Option<f32>,
    /// What the graphics cards are busy with.
    pub work: Work,
    /// Only when asked for.
    pub vram: Option<Vram>,
    pub mem_used: u64,
    pub mem_total: u64,
    pub disks: Vec<Disk>,
    /// Bytes per second.
    pub down: f64,
    pub up: f64,
}
/// How busy the engines of each kind are, 0–1. They work side by side, so this does not add up.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Work {
    pub draw: f32,
    /// `None` where the driver counts computing as drawing, as most do.
    pub compute: Option<f32>,
    pub video: f32,
    pub copy: f32,
}
/// The memory of the card that has the most.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Vram {
    pub card: String,
    pub used: u64,
    pub total: u64,
}
#[derive(Clone, Debug, PartialEq)]
pub struct Process {
    pub exe: String,
    pub cpu: f32,
    /// The part of the graphics card that was asked for.
    pub gpu: f32,
    pub memory: u64,
    /// Only while the memory of the graphics card is asked for.
    pub vram: u64,
}
/// The parts of a graphics card.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Gpu {
    /// Whichever engine is the busiest.
    #[default]
    All,
    Draw,
    Compute,
    Video,
    Copy,
    Memory,
}
/// What the hungriest programs are hungry for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum By {
    Cpu,
    Gpu(Gpu),
    Memory,
}

#[derive(Default)]
pub struct Sampler {
    cpu: (u64, u64),
    gpu: Graphics,
    vram: Option<Memory>,
    net: Option<(u64, u64, Instant)>,
    /// Idle time and clock of each drive, by its number.
    drives: HashMap<u32, (i64, i64)>,
    /// `(creation_time, kernel + user)` per PID for `top()`.
    per_process: HashMap<u32, (u64, u64)>,
    process_total: u64,
    top_at: Option<Instant>,
}

/// Drawing, computing, video, copying and the rest.
const KINDS: usize = 5;
fn kind(engine: &str) -> usize {
    let name = engine.rsplit_once("engtype_").map_or("", |n| n.1).to_ascii_lowercase();
    let starts = |v: &[&str]| v.iter().any(|v| name.starts_with(v));
    if starts(&["3d"]) {
        0
    } else if starts(&["compute", "cuda"]) {
        1
    } else if starts(&["video"]) {
        2
    } else if starts(&["copy"]) {
        3
    } else {
        4
    }
}

/// The counters of the graphics cards that Task Manager reads as well.
#[derive(Default)]
enum Graphics {
    #[default]
    Unasked,
    Missing,
    Open {
        query: PDH_HQUERY,
        counter: PDH_HCOUNTER,
        /// How busy each process keeps the engines of each kind.
        by_process: HashMap<u32, [f32; KINDS]>,
    },
}
impl Drop for Graphics {
    fn drop(&mut self) {
        if let Graphics::Open { query, .. } = self {
            unsafe { PdhCloseQuery(*query) };
        }
    }
}
impl Graphics {
    fn open() -> Graphics {
        unsafe {
            let (mut query, mut counter) = Default::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return Graphics::Missing;
            }
            // The English name, whatever Windows speaks.
            if PdhAddEnglishCounterW(query, w!(r"\GPU Engine(*)\Utilization Percentage"), 0, &mut counter) != 0 {
                PdhCloseQuery(query);
                return Graphics::Missing;
            }
            // The first look only gives something to compare with.
            PdhCollectQueryData(query);
            Graphics::Open { query, counter, by_process: HashMap::new() }
        }
    }
    fn sample(&mut self) -> Option<(f32, Work)> {
        if matches!(self, Graphics::Unasked) {
            *self = Graphics::open();
            return matches!(self, Graphics::Open { .. }).then_some(Default::default());
        }
        let Graphics::Open { query, counter, by_process } = self else { return None };
        if unsafe { PdhCollectQueryData(*query) } != 0 {
            return None;
        }
        let used: Vec<(String, f32)> = values(*counter).into_iter().map(|(n, v)| (n, v as f32 / 100.0)).collect();
        let (all, work, each) = engines(&used);
        *by_process = each;
        Some((all, work))
    }
    fn of(&self, pid: u32, part: Gpu) -> f32 {
        let Graphics::Open { by_process, .. } = self else { return 0.0 };
        let Some(v) = by_process.get(&pid) else { return 0.0 };
        match part {
            Gpu::All | Gpu::Memory => v.iter().copied().fold(0.0, f32::max),
            Gpu::Draw => v[0],
            Gpu::Compute => v[1],
            Gpu::Video => v[2],
            Gpu::Copy => v[3],
        }
    }
}
/// What a counter says of each of its instances.
fn values(counter: PDH_HCOUNTER) -> Vec<(String, f64)> {
    unsafe {
        let (mut size, mut n) = (0u32, 0u32);
        let _ = PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut n, None);
        // The names lie behind the items, in the same piece of memory.
        let each = size_of::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        let mut v = vec![PDH_FMT_COUNTERVALUE_ITEM_W::default(); (size as usize).div_ceil(each)];
        if size == 0 || PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut n, Some(v.as_mut_ptr())) != 0 {
            return vec![];
        }
        let good = v[..(n as usize).min(v.len())].iter().filter(|i| i.FmtValue.CStatus <= PDH_CSTATUS_NEW_DATA);
        good.map(|i| (i.szName.to_string().unwrap_or_default(), i.FmtValue.Anonymous.doubleValue)).collect()
    }
}
/// A card has engines for drawing, copying, video and so on, which work side by side. It is as busy
/// as the busiest of them, and so is it with a process. From names such as
/// `pid_1234_luid_0x00000000_0x0000D6F5_phys_0_eng_0_engtype_3D`.
fn engines(used: &[(String, f32)]) -> (f32, Work, HashMap<u32, [f32; KINDS]>) {
    let (mut all, mut each) = (HashMap::<&str, f32>::new(), HashMap::<u32, [f32; KINDS]>::new());
    for (name, share) in used {
        let Some((pid, engine)) = name.strip_prefix("pid_").and_then(|n| n.split_once('_')) else { continue };
        let Ok(pid) = pid.parse() else { continue };
        *all.entry(engine).or_default() += share;
        if *share > 0.0 {
            let most = &mut each.entry(pid).or_default()[kind(engine)];
            *most = most.max(*share);
        }
    }
    let mut kinds = [None::<f32>; KINDS];
    for (engine, v) in all {
        let most = &mut kinds[kind(engine)];
        *most = Some(most.unwrap_or(0.0).max(v.min(1.0)));
    }
    let of = |n: usize| kinds[n].unwrap_or(0.0);
    (kinds.iter().flatten().copied().fold(0.0, f32::max), Work { draw: of(0), compute: kinds[1], video: of(2), copy: of(3) }, each)
}

/// The memory of the card that has the most, and who fills it. Open only while somebody looks.
struct Memory {
    query: PDH_HQUERY,
    all: PDH_HCOUNTER,
    each: PDH_HCOUNTER,
    /// The card in the names of the counters.
    luid: String,
    now: Vram,
    by_process: HashMap<u32, u64>,
}
impl Drop for Memory {
    fn drop(&mut self) {
        unsafe { PdhCloseQuery(self.query) };
    }
}
impl Memory {
    fn open() -> Option<Memory> {
        unsafe {
            let factory: IDXGIFactory1 = CreateDXGIFactory1().ok()?;
            let cards = (0..).map_while(|n| factory.EnumAdapters1(n).ok()).filter_map(|a| a.GetDesc1().ok());
            let card = cards.filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0).max_by_key(|d| d.DedicatedVideoMemory)?;
            // One that is part of the processor borrows the memory of the computer.
            let own = card.DedicatedVideoMemory >= 512 << 20;
            let mut query = Default::default();
            if PdhOpenQueryW(None, 0, &mut query) != 0 {
                return None;
            }
            let total = if own { card.DedicatedVideoMemory } else { card.SharedSystemMemory } as u64;
            let mut m = Memory {
                query,
                all: Default::default(),
                each: Default::default(),
                luid: format!("luid_0x{:08x}_0x{:08x}", card.AdapterLuid.HighPart, card.AdapterLuid.LowPart),
                now: Vram { card: short(&crate::util::text(&card.Description)), used: 0, total },
                by_process: HashMap::new(),
            };
            let all = if own { w!(r"\GPU Adapter Memory(*)\Dedicated Usage") } else { w!(r"\GPU Adapter Memory(*)\Shared Usage") };
            // "Dedicated Usage" of a process also counts what it only shares with others.
            let each = w!(r"\GPU Process Memory(*)\Local Usage");
            let fine = PdhAddEnglishCounterW(query, all, 0, &mut m.all) == 0 && PdhAddEnglishCounterW(query, each, 0, &mut m.each) == 0;
            fine.then_some(m)
        }
    }
    fn sample(&mut self) -> Option<Vram> {
        if unsafe { PdhCollectQueryData(self.query) } != 0 {
            return None;
        }
        self.now.used = values(self.all).iter().filter(|v| v.0.to_ascii_lowercase().starts_with(&self.luid)).map(|v| v.1 as u64).sum();
        self.by_process = holders(&values(self.each), &self.luid);
        Some(self.now.clone())
    }
    fn of(&self, pid: u32) -> u64 {
        self.by_process.get(&pid).copied().unwrap_or(0)
    }
}
/// From names such as `pid_1234_luid_0x00000000_0x0000D6F5_phys_0`.
fn holders(used: &[(String, f64)], luid: &str) -> HashMap<u32, u64> {
    let mut each = HashMap::new();
    for (name, bytes) in used {
        let Some((pid, card)) = name.strip_prefix("pid_").and_then(|n| n.split_once('_')) else { continue };
        if let (Ok(pid), true) = (pid.parse(), card.to_ascii_lowercase().starts_with(luid)) {
            *each.entry(pid).or_default() += *bytes as u64;
        }
    }
    each
}
/// "NVIDIA GeForce RTX 4070 Laptop GPU" is too long for a small panel.
fn short(name: &str) -> String {
    let name = name.replace("(R)", "").replace("(TM)", "");
    let words: Vec<_> = name.split_whitespace().filter(|w| !matches!(*w, "NVIDIA" | "GeForce" | "AMD" | "Intel" | "GPU" | "Graphics")).collect();
    if words.is_empty() {
        name.trim().into()
    } else {
        words.join(" ")
    }
}

fn ft(t: FILETIME) -> u64 {
    (t.dwHighDateTime as u64) << 32 | t.dwLowDateTime as u64
}
fn cpu_times() -> (u64, u64) {
    let (mut i, mut k, mut u) = Default::default();
    unsafe {
        let _ = GetSystemTimes(Some(&mut i), Some(&mut k), Some(&mut u));
    }
    // Kernel time includes idle time.
    (ft(i), ft(k) + ft(u))
}

impl Sampler {
    pub fn sample(&mut self, disks: bool, disk_activity: bool, vram: bool) -> Stats {
        let (idle, total) = cpu_times();
        let (di, dt) = (idle.saturating_sub(self.cpu.0), total.saturating_sub(self.cpu.1));
        let first = self.cpu.1 == 0;
        self.cpu = (idle, total);
        let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() };
        unsafe {
            let _ = GlobalMemoryStatusEx(&mut m);
        }
        let (rx, tx) = traffic();
        let now = Instant::now();
        let (mut down, mut up) = (0.0, 0.0);
        if let Some((r0, t0, at)) = self.net {
            let s = (now - at).as_secs_f64().max(0.001);
            (down, up) = (rx.saturating_sub(r0) as f64 / s, tx.saturating_sub(t0) as f64 / s);
        }
        self.net = Some((rx, tx, now));
        let mut list = if disks { self::disks() } else { vec![] };
        if disk_activity && !list.is_empty() {
            self.activity(&mut list);
        } else {
            self.drives.clear();
        }
        if !vram {
            self.vram = None;
        } else if self.vram.is_none() {
            self.vram = Memory::open();
        }
        let gpu = self.gpu.sample();
        Stats {
            cpu: if first || dt == 0 { 0.0 } else { 1.0 - di as f32 / dt as f32 },
            gpu: gpu.map(|g| g.0),
            work: gpu.map(|g| g.1).unwrap_or_default(),
            vram: self.vram.as_mut().and_then(Memory::sample),
            mem_used: m.ullTotalPhys - m.ullAvailPhys,
            mem_total: m.ullTotalPhys,
            disks: list,
            down,
            up,
        }
    }

    /// Partitions of one drive share its activity, as in Task Manager.
    fn activity(&mut self, disks: &mut [Disk]) {
        let mut seen = HashMap::new();
        for d in disks {
            let Some(n) = drive(d.letter) else { continue };
            let Some(now) = seen.get(&n).copied().or_else(|| drive_times(n)) else { continue };
            seen.insert(n, now);
            d.busy = self.drives.get(&n).map_or(0.0, |was| busy(*was, now));
        }
        self.drives = seen;
    }

    /// Drop cached per-process timings so reopening the widget starts fresh.
    pub fn clear_top(&mut self) {
        self.per_process.clear();
        self.process_total = 0;
        self.top_at = None;
    }

    /// The hungriest programs, processes of one program added together.
    pub fn top(&mut self, n: usize, by: By) -> Vec<Process> {
        let now = Instant::now();
        let part = if let By::Gpu(part) = by { part } else { Gpu::All };
        // When the widget was closed (e.g. with no stats island on the bar), old deltas are stale.
        if self.top_at.is_some_and(|t| now.saturating_duration_since(t) > Duration::from_secs(5)) {
            self.clear_top();
        }
        let mut by_exe: HashMap<String, (f32, f32, u64, u64)> = HashMap::new();
        let mut seen = HashMap::with_capacity(self.per_process.len());
        let (_, total) = cpu_times();
        let dt = total.saturating_sub(self.process_total).max(1);
        let mut buf = [0u16; 1024];
        unsafe {
            let Ok(s) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) else { return vec![] };
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            let mut more = Process32FirstW(s, &mut e).is_ok();
            while more {
                let pid = e.th32ProcessID;
                if let Some(p) = (pid > 4).then(|| OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()).flatten() {
                    let mut c = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
                    // What Task Manager shows. A Windows that does not know it yet tells what was asked for instead.
                    let exact = GetProcessMemoryInfo(p, &mut c as *mut _ as _, size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32).is_ok();
                    if !exact {
                        c.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
                        let _ = GetProcessMemoryInfo(p, &mut c as *mut _ as _, c.cb);
                    }
                    let (mut a, mut b, mut k, mut u) = Default::default();
                    let _ = GetProcessTimes(p, &mut a, &mut b, &mut k, &mut u);
                    let mut len = buf.len() as u32;
                    let exe = QueryFullProcessImageNameW(p, PROCESS_NAME_WIN32, PWSTR(buf.as_mut_ptr()), &mut len).map(|_| String::from_utf16_lossy(&buf[..len as usize])).unwrap_or_default();
                    let _ = CloseHandle(p);
                    let (created, used) = (ft(a), ft(k) + ft(u));
                    let cpu = process_cpu(self.per_process.get(&pid).copied(), created, used, dt);
                    let gpu = self.gpu.of(pid, part);
                    seen.insert(pid, (created, used));
                    if !exe.is_empty() {
                        let entry = by_exe.entry(exe).or_insert((0.0, 0.0, 0, 0));
                        entry.0 += cpu;
                        entry.1 += gpu;
                        entry.2 += if exact { c.PrivateWorkingSetSize } else { c.PrivateUsage } as u64;
                        entry.3 += self.vram.as_ref().map_or(0, |v| v.of(pid));
                    }
                }
                more = Process32NextW(s, &mut e).is_ok();
            }
            let _ = CloseHandle(s);
        }
        self.per_process = seen;
        self.process_total = total;
        self.top_at = Some(now);
        let mut out: Vec<Process> = by_exe.into_iter().map(|(exe, (cpu, gpu, memory, vram))| Process { exe, cpu, gpu, memory, vram }).collect();
        match by {
            By::Memory => out.sort_by_key(|p| std::cmp::Reverse(p.memory)),
            By::Cpu => out.sort_by(|a, b| b.cpu.total_cmp(&a.cpu).then(b.memory.cmp(&a.memory))),
            By::Gpu(Gpu::Memory) => {
                out.retain(|p| p.vram > 0);
                out.sort_by_key(|p| std::cmp::Reverse(p.vram));
            }
            By::Gpu(part) => {
                // Who does not use a part has no place in its list.
                out.retain(|p| part == Gpu::All || p.gpu > 0.0);
                out.sort_by(|a, b| b.gpu.total_cmp(&a.gpu).then(b.memory.cmp(&a.memory)));
            }
        }
        out.truncate(n);
        out
    }
}

fn process_cpu(old: Option<(u64, u64)>, created: u64, used: u64, dt: u64) -> f32 {
    match old {
        // Ignore a reused PID so a new process does not inherit an old one's CPU delta.
        Some((old_created, old_used)) if old_created == created && dt > 0 => used.saturating_sub(old_used) as f32 / dt as f32,
        _ => 0.0,
    }
}

fn traffic() -> (u64, u64) {
    unsafe {
        // Only the interface that leads to the internet; virtual ones would count twice.
        let mut i = 0u32;
        if GetBestInterface(u32::from_le_bytes([1, 1, 1, 1]), &mut i) != 0 {
            return (0, 0);
        }
        let mut row = MIB_IF_ROW2 { InterfaceIndex: i, ..Default::default() };
        if GetIfEntry2(&mut row).is_err() {
            return (0, 0);
        }
        (row.InOctets, row.OutOctets)
    }
}

/// The part of the time between two readings of (idle time, clock) that was not idle.
fn busy(was: (i64, i64), now: (i64, i64)) -> f32 {
    let (idle, time) = (now.0 - was.0, now.1 - was.1);
    if time <= 0 {
        return 0.0;
    }
    (1.0 - idle as f64 / time as f64).clamp(0.0, 1.0) as f32
}
/// Ask a drive something that needs no rights and does not wake it up.
fn ask<T: Default>(path: &str, code: u32) -> Option<T> {
    unsafe {
        let h = CreateFileW(&HSTRING::from(path), 0, FILE_SHARE_READ | FILE_SHARE_WRITE, None, OPEN_EXISTING, Default::default(), None).ok()?;
        let (mut out, mut n) = (T::default(), 0u32);
        let done = DeviceIoControl(h, code, None, 0, Some(&mut out as *mut T as _), size_of::<T>() as u32, Some(&mut n), None);
        let _ = CloseHandle(h);
        done.ok().map(|_| out)
    }
}
/// The number of the drive a letter is on. A volume over several drives has none.
fn drive(letter: char) -> Option<u32> {
    ask::<STORAGE_DEVICE_NUMBER>(&format!(r"\\.\{letter}:"), IOCTL_STORAGE_GET_DEVICE_NUMBER).map(|d| d.DeviceNumber)
}
fn drive_times(n: u32) -> Option<(i64, i64)> {
    ask::<DISK_PERFORMANCE>(&format!(r"\\.\PhysicalDrive{n}"), IOCTL_DISK_PERFORMANCE).map(|p| (p.IdleTime, p.QueryTime))
}

/// The letters of the disks that are built in, or behave like it.
pub(crate) fn fixed() -> Vec<char> {
    const FIXED: u32 = 3;
    let mask = unsafe { GetLogicalDrives() };
    let letters = (0..26u32).filter(|i| mask & (1 << i) != 0).map(|i| (b'A' + i as u8) as char);
    letters.filter(|l| unsafe { GetDriveTypeW(&HSTRING::from(format!("{l}:\\"))) == FIXED }).collect()
}
pub fn disks() -> Vec<Disk> {
    fixed()
        .into_iter()
        .filter_map(|letter| unsafe {
            let root = HSTRING::from(format!("{letter}:\\"));
            let (mut free, mut total) = (0u64, 0u64);
            GetDiskFreeSpaceExW(&root, Some(&mut free), Some(&mut total), None).ok()?;
            let mut b = [0u16; 64];
            let _ = GetVolumeInformationW(&root, Some(&mut b), None, None, None, None);
            (total > 0).then(|| Disk { letter, label: crate::util::text(&b), free, total, busy: 0.0 })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_card_is_as_busy_as_its_busiest_engine() {
        let used = [
            ("pid_10_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 0.3),
            ("pid_20_luid_0x0_0x1_phys_0_eng_0_engtype_3D", 0.2),
            ("pid_10_luid_0x0_0x1_phys_0_eng_3_engtype_VideoDecode", 0.4),
            ("pid_20_luid_0x0_0x2_phys_0_eng_0_engtype_3D", 0.1),
            ("_Total", 0.9),
        ];
        let (all, work, each) = engines(&used.map(|(n, v)| (n.to_string(), v)));
        assert_eq!(all, 0.5);
        assert_eq!(work, Work { draw: 0.5, compute: None, video: 0.4, copy: 0.0 });
        assert_eq!((each[&10], each[&20], each.len()), ([0.3, 0.0, 0.4, 0.0, 0.0], [0.2, 0.0, 0.0, 0.0, 0.0], 2));
        assert_eq!(engines(&[]).0, 0.0);
        // Rounding may add up to a little more than everything.
        assert_eq!(engines(&[("pid_1_a".into(), 0.7), ("pid_2_a".into(), 0.4)]).0, 1.0);
    }
    #[test]
    fn the_engines_of_a_card_have_kinds() {
        let work = |name: &str| engines(&[(format!("pid_1_luid_0x0_0x1_phys_0_eng_0_engtype_{name}"), 0.5)]).1;
        assert_eq!(work("Compute_0").compute, Some(0.5));
        assert_eq!(work("Cuda").compute, Some(0.5));
        assert_eq!((work("VideoEncode").video, work("Copy").copy), (0.5, 0.5));
        assert_eq!(work("Security"), Work::default());
        // Such an engine has its place even while it rests.
        assert_eq!(engines(&[("pid_1_luid_0x0_0x1_phys_0_eng_2_engtype_Compute_0".into(), 0.0)]).1.compute, Some(0.0));
    }
    #[test]
    fn memory_is_counted_on_one_card() {
        let used = [("pid_10_luid_0x00000000_0x000188B8_phys_0", 100.0), ("pid_10_luid_0x00000000_0x00018821_phys_0", 7.0), ("_Total", 9.0)];
        let each = holders(&used.map(|(n, v)| (n.to_string(), v)), "luid_0x00000000_0x000188b8");
        assert_eq!((each[&10], each.len()), (100, 1));
        assert_eq!(short("NVIDIA GeForce RTX 4070 Laptop GPU"), "RTX 4070 Laptop");
        assert_eq!(short("Intel(R) UHD Graphics"), "UHD");
        assert_eq!(short("AMD Graphics"), "AMD Graphics");
    }
    #[test]
    fn activity_is_the_time_not_idle() {
        assert_eq!(busy((0, 0), (75, 100)), 0.25);
        assert_eq!(busy((50, 100), (50, 200)), 1.0);
        // The two clocks are not read at the very same moment.
        assert_eq!(busy((0, 0), (101, 100)), 0.0);
        assert_eq!(busy((10, 100), (10, 100)), 0.0);
        // After a drive was taken out and another has its number.
        assert_eq!(busy((500, 900), (1, 2)), 0.0);
    }
    #[test]
    fn process_cpu_ignores_reused_pids_and_clears_state() {
        assert_eq!(process_cpu(None, 10, 50, 100), 0.0);
        assert_eq!(process_cpu(Some((10, 20)), 10, 45, 100), 0.25);
        assert_eq!(process_cpu(Some((10, 20)), 99, 45, 100), 0.0);
        let mut s = Sampler { process_total: 123, top_at: Some(Instant::now()), ..Default::default() };
        s.per_process.insert(42, (10, 20));
        s.clear_top();
        assert!(s.per_process.is_empty());
        assert_eq!(s.process_total, 0);
        assert!(s.top_at.is_none());
    }
    #[test]
    fn sample_skips_disks_and_clears_drive_history_when_unused() {
        let mut s = Sampler::default();
        s.drives.insert(0, (10, 20));
        let out = s.sample(false, false, false);
        assert!(out.disks.is_empty());
        assert!(s.drives.is_empty());
    }
}
