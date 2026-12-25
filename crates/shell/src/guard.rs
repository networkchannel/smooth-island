//! A second, tiny process that waits for the first one to end. However that happens, the
//! Windows taskbar comes back.
use smooth_platform::{taskbar, util};
use std::os::windows::process::CommandExt;
use std::process::Command;
use std::time::Duration;
use windows::core::HSTRING;
use windows::Win32::Foundation::*;
use windows::Win32::System::Threading::*;

/// What a program that has panicked ends with.
pub const PANIC: u32 = 101;
const MAX_RESTARTS: usize = 3;
const RESTART_WINDOW_SECS: i64 = 60;

fn quit_flag_path() -> std::path::PathBuf {
    util::data_dir().join("user_quit.flag")
}
fn restart_log_path() -> std::path::PathBuf {
    util::data_dir().join("guard_restarts.txt")
}

/// Record that the user (or OS shutdown) intentionally stopped Smooth.
pub fn mark_user_quit() {
    let _ = std::fs::create_dir_all(util::data_dir());
    let _ = std::fs::write(quit_flag_path(), b"1");
}
/// Clear the intentional-quit marker when Smooth starts normally.
pub fn clear_user_quit() {
    let _ = std::fs::remove_file(quit_flag_path());
}
fn user_quit_marked() -> bool {
    quit_flag_path().exists()
}
pub fn persistence_enabled() -> bool {
    smooth_core::config::Config::load(&util::data_dir().join("config.toml")).general.persistence
}
fn allow_restart_in(path: &std::path::Path, now: i64) -> bool {
    let mut times: Vec<i64> =
        std::fs::read_to_string(path).unwrap_or_default().lines().filter_map(|l| l.trim().parse::<i64>().ok()).filter(|t| now.saturating_sub(*t) < RESTART_WINDOW_SECS && *t <= now + 5).collect();
    if times.len() >= MAX_RESTARTS {
        return false;
    }
    times.push(now);
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let body = times.iter().map(i64::to_string).collect::<Vec<_>>().join("\n");
    let _ = std::fs::write(path, body);
    true
}
pub fn record_restart_allowed() -> bool {
    allow_restart_in(&restart_log_path(), util::now())
}

fn spawn(how: &str, pid: u32) {
    if let Ok(exe) = std::env::current_exe() {
        // Its own process group, so closing a console does not take it along.
        let _ = Command::new(exe).args([how, &pid.to_string()]).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
    }
}
pub fn start() {
    spawn("--guard", std::process::id());
}
/// The guard is started by a process that ends at once. That way it belongs to nobody, and
/// "End process tree" in Task Manager does not reach it.
pub fn detach(pid: u32) {
    spawn("--watch", pid);
}

/// The guard itself.
pub fn watch(pid: u32) {
    let code = unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION, false, pid) else {
            return taskbar::restore();
        };
        // Holds almost nothing in memory while it waits.
        let _ = SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX);
        let started = util::now();
        WaitForSingleObject(p, INFINITE);
        let mut code = 0;
        let _ = GetExitCodeProcess(p, &mut code);
        let _ = CloseHandle(p);
        (code, util::now() - started)
    };
    let persistent = persistence_enabled() && !user_quit_marked();
    if persistent && !running() && record_restart_allowed() {
        std::thread::sleep(Duration::from_millis(800));
        if !running() && !user_quit_marked() {
            if let Ok(exe) = std::env::current_exe() {
                let _ = Command::new(exe).creation_flags(CREATE_NEW_PROCESS_GROUP.0 | DETACHED_PROCESS.0).spawn();
            }
        }
        return;
    }
    // The next copy may be there already. It looks after the taskbar itself.
    if !running() {
        taskbar::restore();
    }
    let second = Duration::from_secs(1);
    std::thread::sleep(second * 2);
    taskbar::settle();
    // Come back after a crash, but not in circles, and not when somebody ended it on purpose.
    let (code, lived) = code;
    if (code == PANIC || code >= 0xC000_0000) && lived > 60 {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
        return;
    }
    // Explorer itself may be down, or just starting. Wait until there is a taskbar to give back,
    // unless another copy has taken over.
    for _ in 0..600 {
        if !taskbar::hidden() || running() {
            break;
        }
        std::thread::sleep(second);
        taskbar::restore();
        if !taskbar::hidden() {
            std::thread::sleep(second * 2);
            taskbar::settle();
        }
    }
}

/// Each data folder has its own instance.
fn name() -> HSTRING {
    let id = util::data_dir().to_string_lossy().to_lowercase().bytes().fold(0xcbf2_9ce4_8422_2325u64, |h, b| (h ^ b as u64).wrapping_mul(0x100_0000_01b3));
    HSTRING::from(format!("Local\\SmoothShell-{id:016x}"))
}
fn running() -> bool {
    unsafe { OpenMutexW(SYNCHRONIZATION_SYNCHRONIZE, false, &name()).map(|m| CloseHandle(m)).is_ok() }
}
/// `true` when this is the only instance using this data folder.
pub fn alone() -> bool {
    unsafe {
        let Ok(m) = CreateMutexW(None, false, &name()) else { return false };
        // Kept open until the process ends, but not if it belongs to somebody else: it would outlive them.
        let ours = GetLastError() != ERROR_ALREADY_EXISTS;
        if !ours {
            let _ = CloseHandle(m);
        }
        ours
    }
}
/// Wait for a process to end, but not for longer than that.
pub fn ended(pid: u32, time: Duration) -> bool {
    unsafe {
        let Ok(p) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) else { return true };
        let gone = WaitForSingleObject(p, time.as_millis() as u32) == WAIT_OBJECT_0;
        let _ = CloseHandle(p);
        gone
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn restart_guard_limits_bursts() {
        let dir = std::env::temp_dir().join(format!("smooth-guard-test-{}", std::process::id()));
        let path = dir.join("restarts.txt");
        let _ = std::fs::remove_file(&path);
        assert!(allow_restart_in(&path, 100));
        assert!(allow_restart_in(&path, 110));
        assert!(allow_restart_in(&path, 120));
        assert!(!allow_restart_in(&path, 130));
        // After the 60s window expires, restarts are allowed again.
        assert!(allow_restart_in(&path, 170));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
