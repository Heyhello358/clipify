use once_cell::sync::Lazy;
use std::collections::HashSet;
use std::sync::Mutex;

static BLOCKED: Lazy<Mutex<HashSet<String>>> = Lazy::new(|| {
    Mutex::new(
        [
            "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe",
            "vivaldi.exe", "chromium.exe", "iexplore.exe", "waterfox.exe",
            "discord.exe", "slack.exe", "teams.exe", "telegram.exe", "whatsapp.exe",
            "signal.exe", "skype.exe", "zoom.exe", "element.exe",
            "explorer.exe", "searchhost.exe", "shellhost.exe", "applicationframehost.exe",
            "textinputhost.exe", "systemsettings.exe", "taskmgr.exe", "cmd.exe",
            "powershell.exe", "windowsterminal.exe", "code.exe", "devenv.exe",
            "notepad.exe", "snipaste.exe", "sharex.exe", "clipify.exe",
        ]
        .into_iter()
        .map(String::from)
        .collect(),
    )
});

pub fn default_blocklist() -> Vec<String> {
    [
        "chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe",
        "vivaldi.exe", "chromium.exe", "iexplore.exe", "waterfox.exe",
        "discord.exe", "slack.exe", "teams.exe", "telegram.exe", "whatsapp.exe",
        "signal.exe", "skype.exe", "zoom.exe", "element.exe",
        "explorer.exe", "searchhost.exe", "shellhost.exe", "applicationframehost.exe",
        "textinputhost.exe", "systemsettings.exe", "taskmgr.exe", "cmd.exe",
        "powershell.exe", "windowsterminal.exe", "code.exe", "devenv.exe",
        "notepad.exe", "snipaste.exe", "sharex.exe", "clipify.exe",
    ]
    .into_iter()
    .map(String::from)
    .collect()
}

pub fn get_blocklist() -> Vec<String> {
    let mut v: Vec<String> = BLOCKED.lock().unwrap().iter().cloned().collect();
    v.sort();
    v
}

pub fn set_blocklist(list: Vec<String>) {
    let mut set = HashSet::new();
    for p in list {
        let p = p.trim().to_lowercase();
        if !p.is_empty() {
            set.insert(if p.ends_with(".exe") { p } else { format!("{}.exe", p) });
        }
    }
    *BLOCKED.lock().unwrap() = set;
}

fn is_blocked(process: &str) -> bool {
    BLOCKED.lock().unwrap().contains(&process.to_lowercase())
}

#[derive(Clone)]
pub struct WinInfo {
    pub hwnd: isize,
    pub title: String,
    pub process: String,
}

#[cfg(windows)]
mod imp {
    use super::{is_blocked, WinInfo};
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, MAX_PATH};
    use windows::Win32::System::ProcessStatus::GetModuleBaseNameW;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<WinInfo>);
        if IsWindowVisible(hwnd).as_bool() {
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if !title.trim().is_empty() {
                    let mut pid = 0u32;
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if let Some(process) = process_name(pid) {
                        if !is_blocked(&process) {
                            list.push(WinInfo {
                                hwnd: hwnd.0 as isize,
                                title,
                                process,
                            });
                        }
                    }
                }
            }
        }
        BOOL(1)
    }

    unsafe fn process_name(pid: u32) -> Option<String> {
        let handle = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
        let mut buf = [0u16; MAX_PATH as usize];
        let len = GetModuleBaseNameW(handle, None, &mut buf);
        if len == 0 {
            return None;
        }
        Some(String::from_utf16_lossy(&buf[..len as usize]))
    }

    pub fn list_game_windows() -> Vec<WinInfo> {
        let mut list = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }

    pub fn foreground_game() -> Option<WinInfo> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0 as isize == 0 {
                return None;
            }
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len == 0 {
                return None;
            }
            let title = String::from_utf16_lossy(&buf[..len as usize]);
            let mut pid = 0u32;
            GetWindowThreadProcessId(hwnd, Some(&mut pid));
            let process = process_name(pid).unwrap_or_default();
            if is_blocked(&process) || process.is_empty() {
                return None;
            }
            Some(WinInfo {
                hwnd: hwnd.0 as isize,
                title,
                process,
            })
        }
    }
}

#[cfg(windows)]
pub use imp::{foreground_game, list_game_windows};

#[cfg(not(windows))]
pub fn list_game_windows() -> Vec<WinInfo> {
    vec![]
}
#[cfg(not(windows))]
pub fn foreground_game() -> Option<WinInfo> {
    None
}
