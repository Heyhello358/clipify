use chrono::Local;
use once_cell::sync::Lazy;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

static BLOCKED_PROCESSES: Lazy<HashSet<&'static str>> = Lazy::new(|| {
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
    .collect()
});

#[derive(Default)]
struct AppState {
    seconds: Mutex<u16>,
    recording: Mutex<bool>,
    discord_user: Mutex<Option<String>>,
    minecraft_links: Mutex<HashSet<String>>,
}

#[derive(Serialize, Clone)]
struct Status {
    recording: bool,
    game: Option<String>,
    window_title: Option<String>,
    process_name: Option<String>,
    replay_seconds: u16,
    discord_user: Option<String>,
}

#[derive(Serialize, Clone)]
struct ClipInfo {
    id: String,
    name: String,
    path: String,
    created_at: String,
    game: Option<String>,
    duration_secs: u16,
}

#[derive(Deserialize)]
struct MinecraftLinkRequest {
    server_id: String,
    api_key: String,
    player_name: String,
    command_template: String,
}

fn clips_dir() -> PathBuf {
    let base = dirs::document_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Clipify").join("clips");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn links_store_path() -> PathBuf {
    let base = dirs::data_local_dir()
        .or_else(dirs::home_dir)
        .unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Clipify");
    let _ = fs::create_dir_all(&dir);
    dir.join("minecraft_links.json")
}

fn load_links() -> HashSet<String> {
    let path = links_store_path();
    if let Ok(data) = fs::read_to_string(path) {
        if let Ok(v) = serde_json::from_str::<Vec<String>>(&data) {
            return v.into_iter().collect();
        }
    }
    HashSet::new()
}

fn save_links(set: &HashSet<String>) {
    let v: Vec<_> = set.iter().cloned().collect();
    let _ = fs::write(links_store_path(), serde_json::to_string_pretty(&v).unwrap_or_default());
}

#[cfg(windows)]
mod win {
    use super::BLOCKED_PROCESSES;
    use windows::Win32::Foundation::{BOOL, HWND, LPARAM, MAX_PATH};
    use windows::Win32::System::ProcessStatus::GetModuleBaseNameW;
    use windows::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION};
    use windows::Win32::UI::WindowsAndMessaging::{
        EnumWindows, GetForegroundWindow, GetWindowTextW, GetWindowThreadProcessId, IsWindowVisible,
    };

    #[derive(Clone)]
    pub struct WinInfo {
        pub hwnd: isize,
        pub title: String,
        pub process: String,
    }

    unsafe extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
        let list = &mut *(lparam.0 as *mut Vec<WinInfo>);
        if IsWindowVisible(hwnd).as_bool() {
            let mut buf = [0u16; 512];
            let len = GetWindowTextW(hwnd, &mut buf);
            if len > 0 {
                let title = String::from_utf16_lossy(&buf[..len as usize]);
                if title.trim().is_empty() {
                    return BOOL(1);
                }
                let mut pid = 0u32;
                GetWindowThreadProcessId(hwnd, Some(&mut pid));
                let process = process_name(pid).unwrap_or_default();
                if !process.is_empty() && !BLOCKED_PROCESSES.contains(process.to_lowercase().as_str()) {
                    list.push(WinInfo {
                        hwnd: hwnd.0 as isize,
                        title,
                        process,
                    });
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
        let mut list: Vec<WinInfo> = Vec::new();
        unsafe {
            let _ = EnumWindows(Some(enum_proc), LPARAM(&mut list as *mut _ as isize));
        }
        list
    }

    pub fn foreground_game() -> Option<WinInfo> {
        unsafe {
            let hwnd = GetForegroundWindow();
            if hwnd.0.is_null() {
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
            let lower = process.to_lowercase();
            if BLOCKED_PROCESSES.contains(lower.as_str()) || process.is_empty() {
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

#[cfg(not(windows))]
mod win {
    #[derive(Clone)]
    pub struct WinInfo {
        pub hwnd: isize,
        pub title: String,
        pub process: String,
    }
    pub fn list_game_windows() -> Vec<WinInfo> { vec![] }
    pub fn foreground_game() -> Option<WinInfo> { None }
}

fn find_ffmpeg() -> Option<String> {
    if Command::new("ffmpeg").arg("-version").output().is_ok() {
        return Some("ffmpeg".into());
    }
    for p in [r"C:\ffmpeg\bin\ffmpeg.exe", r"C:\Program Files\ffmpeg\bin\ffmpeg.exe"] {
        if PathBuf::from(p).exists() {
            return Some(p.into());
        }
    }
    None
}

#[tauri::command]
fn get_status(state: tauri::State<AppState>) -> Status {
    let fg = win::foreground_game();
    Status {
        recording: *state.recording.lock().unwrap(),
        game: fg.as_ref().map(|w| {
            w.process.trim_end_matches(".exe").trim_end_matches(".EXE").to_string()
        }),
        window_title: fg.as_ref().map(|w| w.title.clone()),
        process_name: fg.as_ref().map(|w| w.process.clone()),
        replay_seconds: *state.seconds.lock().unwrap(),
        discord_user: state.discord_user.lock().unwrap().clone(),
    }
}

#[tauri::command]
fn list_game_windows() -> Vec<(String, String)> {
    win::list_game_windows()
        .into_iter()
        .map(|w| (w.title, w.process))
        .collect()
}

#[tauri::command]
fn set_replay_duration(seconds: u16, state: tauri::State<AppState>) -> Result<(), String> {
    if ![15, 30, 60, 120].contains(&seconds) {
        return Err("Use 15, 30, 60, or 120 seconds".into());
    }
    *state.seconds.lock().map_err(|e| e.to_string())? = seconds;
    Ok(())
}

#[tauri::command]
fn list_clips() -> Result<Vec<ClipInfo>, String> {
    let dir = clips_dir();
    let mut clips = Vec::new();
    if let Ok(entries) = fs::read_dir(&dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().and_then(|e| e.to_str()) == Some("mp4") {
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("clip.mp4").to_string();
                let meta = entry.metadata().ok();
                let created = meta
                    .and_then(|m| m.modified().ok())
                    .map(|t| {
                        let dt: chrono::DateTime<Local> = t.into();
                        dt.format("%Y-%m-%d %H:%M").to_string()
                    })
                    .unwrap_or_else(|| "—".into());
                clips.push(ClipInfo {
                    id: name.clone(),
                    name,
                    path: path.to_string_lossy().to_string(),
                    created_at: created,
                    game: None,
                    duration_secs: 0,
                });
            }
        }
    }
    clips.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(clips)
}

#[tauri::command]
fn save_clip(app: AppHandle, state: tauri::State<AppState>) -> Result<String, String> {
    if *state.recording.lock().unwrap() {
        return Err("Already recording".into());
    }
    let game = win::foreground_game().ok_or_else(|| {
        "No game window detected. Focus a game (not browser/Discord/etc.) and try again.".to_string()
    })?;
    let seconds = *state.seconds.lock().unwrap();
    let ffmpeg = find_ffmpeg().ok_or_else(|| {
        "FFmpeg not found. Install FFmpeg and add it to PATH, then restart Clipify.".to_string()
    })?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let safe_game = game
        .process
        .trim_end_matches(".exe")
        .chars()
        .map(|c| if c.is_alphanumeric() { c } else { '_' })
        .collect::<String>();
    let filename = format!("{}_{}s_{}.mp4", safe_game, seconds, stamp);
    let out_path = clips_dir().join(&filename);
    *state.recording.lock().unwrap() = true;
    let _ = app.emit("clip-status", format!("Recording {} for {}s…", game.title, seconds));
    let title = game.title.clone();
    let out = out_path.to_string_lossy().to_string();
    let secs = seconds.to_string();
    let result = Command::new(&ffmpeg)
        .args([
            "-y", "-f", "gdigrab", "-framerate", "30", "-t", &secs,
            "-i", &format!("title={}", title),
            "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-an", &out,
        ])
        .output();
    *state.recording.lock().unwrap() = false;
    match result {
        Ok(output) if output.status.success() => {
            let _ = app.emit("clip-saved", filename.clone());
            Ok(out)
        }
        Ok(output) => {
            let err = String::from_utf8_lossy(&output.stderr);
            Err(format!(
                "FFmpeg failed. Make sure the game window title is unique. {}",
                err.chars().take(400).collect::<String>()
            ))
        }
        Err(e) => Err(format!("Failed to start FFmpeg: {}", e)),
    }
}

#[tauri::command]
fn set_startup(_enabled: bool) -> Result<(), String> { Ok(()) }

#[tauri::command]
fn set_discord_user(name: Option<String>, state: tauri::State<AppState>) -> Result<(), String> {
    *state.discord_user.lock().map_err(|e| e.to_string())? = name;
    Ok(())
}

#[tauri::command]
fn open_url(url: String) -> Result<(), String> {
    #[cfg(windows)]
    {
        Command::new("cmd").args(["/C", "start", "", &url]).spawn().map_err(|e| e.to_string())?;
    }
    #[cfg(not(windows))]
    {
        Command::new("xdg-open").arg(&url).spawn().map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn minecraft_request_link(
    req: MinecraftLinkRequest,
    state: tauri::State<AppState>,
) -> Result<String, String> {
    if req.api_key.trim().is_empty() || req.player_name.trim().is_empty() {
        return Err("API key and player name are required".into());
    }
    if req.command_template.trim().is_empty() {
        return Err("Command template is required (use {clipify_user} for the name)".into());
    }
    let clipify_user = state
        .discord_user
        .lock()
        .unwrap()
        .clone()
        .unwrap_or_else(|| "clipify_guest".into());
    let key = format!(
        "{}|{}|{}",
        req.server_id.trim().to_lowercase(),
        req.player_name.trim().to_lowercase(),
        clipify_user.to_lowercase()
    );
    let mut links = state.minecraft_links.lock().map_err(|e| e.to_string())?;
    if links.is_empty() {
        *links = load_links();
    }
    if links.contains(&key) {
        return Err(
            "This Minecraft user was already linked once for this server on this Clipify account."
                .into(),
        );
    }
    let command = req
        .command_template
        .replace("{clipify_user}", &clipify_user)
        .replace("{player}", &req.player_name)
        .replace("{mc_user}", &req.player_name);
    links.insert(key);
    save_links(&links);
    Ok(format!(
        "Linked once. Command that would be sent to the server console:\n{}",
        command
    ))
}

pub fn run() {
    let shortcut = Shortcut::new(Some(Modifiers::empty()), Code::F8);
    tauri::Builder::default()
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _, event| {
                    if event.state() == ShortcutState::Pressed {
                        let handle = app.clone();
                        std::thread::spawn(move || {
                            let _ = handle.emit("clip-save-requested", ());
                        });
                    }
                })
                .build(),
        )
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            seconds: Mutex::new(30),
            recording: Mutex::new(false),
            discord_user: Mutex::new(None),
            minecraft_links: Mutex::new(HashSet::new()),
        })
        .setup(move |app| {
            app.global_shortcut().register(shortcut)?;
            let _ = clips_dir();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            set_replay_duration,
            save_clip,
            set_startup,
            list_clips,
            list_game_windows,
            set_discord_user,
            open_url,
            minecraft_request_link
        ])
        .run(tauri::generate_context!())
        .expect("Clipify failed to start");
}
