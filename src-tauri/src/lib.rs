use chrono::Local;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::Command;
use std::sync::Mutex;
use tauri::{AppHandle, Emitter};
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

mod auth;
mod win;
use auth::{avatar_url, clear_session, discord_oauth_login, friend_suggestions, load_session, open_browser, DiscordSession, OWNER_DISCORD_ID};

struct AppState {
    seconds: Mutex<u16>,
    recording: Mutex<bool>,
    discord: Mutex<Option<DiscordSession>>,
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
    discord_avatar: Option<String>,
    discord_id: Option<String>,
    logged_in: bool,
    is_owner: bool,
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
    let base = dirs::document_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Clipify").join("clips");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn links_store_path() -> PathBuf {
    let base = dirs::data_local_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Clipify");
    let _ = fs::create_dir_all(&dir);
    dir.join("minecraft_links.json")
}

fn load_links() -> HashSet<String> {
    if let Ok(data) = fs::read_to_string(links_store_path()) {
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
    let disc = state.discord.lock().unwrap().clone();
    let is_owner = disc.as_ref().map(|d| d.user_id == OWNER_DISCORD_ID).unwrap_or(false);
    Status {
        recording: *state.recording.lock().unwrap(),
        game: fg.as_ref().map(|w| w.process.trim_end_matches(".exe").trim_end_matches(".EXE").to_string()),
        window_title: fg.as_ref().map(|w| w.title.clone()),
        process_name: fg.as_ref().map(|w| w.process.clone()),
        replay_seconds: *state.seconds.lock().unwrap(),
        discord_user: disc.as_ref().map(|d| d.global_name.clone().unwrap_or_else(|| d.username.clone())),
        discord_avatar: disc.as_ref().and_then(|d| avatar_url(&d.user_id, &d.avatar, &d.discriminator)),
        discord_id: disc.as_ref().map(|d| d.user_id.clone()),
        logged_in: disc.is_some(),
        is_owner,
    }
}

#[tauri::command]
fn discord_login(state: tauri::State<AppState>) -> Result<Status, String> {
    let session = discord_oauth_login()?;
    *state.discord.lock().map_err(|e| e.to_string())? = Some(session);
    Ok(get_status(state))
}

#[tauri::command]
fn discord_logout(state: tauri::State<AppState>) -> Result<(), String> {
    *state.discord.lock().map_err(|e| e.to_string())? = None;
    clear_session();
    Ok(())
}

#[tauri::command]
fn discord_friend_suggestions(state: tauri::State<AppState>) -> Result<Vec<auth::FriendSuggestion>, String> {
    let disc = state.discord.lock().map_err(|e| e.to_string())?.clone().ok_or_else(|| "Not logged in".to_string())?;
    friend_suggestions(&disc.token)
}

#[tauri::command]
fn list_game_windows() -> Vec<(String, String)> {
    win::list_game_windows().into_iter().map(|w| (w.title, w.process)).collect()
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
                let created = entry.metadata().ok().and_then(|m| m.modified().ok()).map(|t| {
                    let dt: chrono::DateTime<Local> = t.into();
                    dt.format("%Y-%m-%d %H:%M").to_string()
                }).unwrap_or_else(|| "—".into());
                clips.push(ClipInfo {
                    id: name.clone(), name, path: path.to_string_lossy().to_string(),
                    created_at: created, game: None, duration_secs: 0,
                });
            }
        }
    }
    clips.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(clips)
}

#[tauri::command]
fn save_clip(app: AppHandle, state: tauri::State<AppState>) -> Result<String, String> {
    if state.discord.lock().unwrap().is_none() {
        return Err("Log in with Discord first".into());
    }
    if *state.recording.lock().unwrap() {
        return Err("Already recording".into());
    }
    let game = win::foreground_game().ok_or_else(|| "No game window detected. Focus a game and try again.".to_string())?;
    let seconds = *state.seconds.lock().unwrap();
    let ffmpeg = find_ffmpeg().ok_or_else(|| "FFmpeg not found. Install FFmpeg and add it to PATH.".to_string())?;
    let stamp = Local::now().format("%Y%m%d_%H%M%S");
    let safe_game: String = game.process.trim_end_matches(".exe").chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    let filename = format!("{}_{}s_{}.mp4", safe_game, seconds, stamp);
    let out_path = clips_dir().join(&filename);
    *state.recording.lock().unwrap() = true;
    let _ = app.emit("clip-status", format!("Recording {} for {}s…", game.title, seconds));
    let title = game.title.clone();
    let out = out_path.to_string_lossy().to_string();
    let secs = seconds.to_string();
    let result = Command::new(&ffmpeg).args([
        "-y", "-f", "gdigrab", "-framerate", "30", "-t", &secs,
        "-i", &format!("title={}", title),
        "-c:v", "libx264", "-preset", "veryfast", "-pix_fmt", "yuv420p", "-an", &out,
    ]).output();
    *state.recording.lock().unwrap() = false;
    match result {
        Ok(output) if output.status.success() => {
            let _ = app.emit("clip-saved", filename.clone());
            Ok(out)
        }
        Ok(output) => Err(format!("FFmpeg failed. {}", String::from_utf8_lossy(&output.stderr).chars().take(400).collect::<String>())),
        Err(e) => Err(format!("Failed to start FFmpeg: {}", e)),
    }
}

#[tauri::command]
fn set_startup(_enabled: bool) -> Result<(), String> { Ok(()) }

#[tauri::command]
fn open_url(url: String) -> Result<(), String> { open_browser(&url) }

#[tauri::command]
fn minecraft_request_link(req: MinecraftLinkRequest, state: tauri::State<AppState>) -> Result<String, String> {
    if state.discord.lock().unwrap().is_none() {
        return Err("Log in with Discord first".into());
    }
    if req.api_key.trim().is_empty() || req.player_name.trim().is_empty() {
        return Err("API key and player name are required".into());
    }
    if req.command_template.trim().is_empty() {
        return Err("Command template is required".into());
    }
    let clipify_user = state.discord.lock().unwrap().as_ref()
        .map(|d| d.global_name.clone().unwrap_or_else(|| d.username.clone()))
        .unwrap_or_else(|| "clipify_guest".into());
    let key = format!("{}|{}|{}", req.server_id.trim().to_lowercase(), req.player_name.trim().to_lowercase(), clipify_user.to_lowercase());
    let mut links = state.minecraft_links.lock().map_err(|e| e.to_string())?;
    if links.is_empty() { *links = load_links(); }
    if links.contains(&key) {
        return Err("Already linked once for this server on this Clipify account.".into());
    }
    let command = req.command_template
        .replace("{clipify_user}", &clipify_user)
        .replace("{player}", &req.player_name)
        .replace("{mc_user}", &req.player_name);
    links.insert(key);
    save_links(&links);
    Ok(format!("Linked once. Command:\n{}", command))
}

fn blocklist_path() -> PathBuf {
    let base = dirs::data_local_dir().or_else(dirs::home_dir).unwrap_or_else(|| PathBuf::from("."));
    let dir = base.join("Clipify");
    let _ = fs::create_dir_all(&dir);
    dir.join("blocklist.json")
}

fn load_blocklist_from_disk() {
    if let Ok(data) = fs::read_to_string(blocklist_path()) {
        if let Ok(v) = serde_json::from_str::<Vec<String>>(&data) {
            if !v.is_empty() {
                win::set_blocklist(v);
            }
        }
    }
}

fn save_blocklist_to_disk(list: &[String]) {
    let _ = fs::write(blocklist_path(), serde_json::to_string_pretty(list).unwrap_or_default());
}

fn require_owner(state: &tauri::State<AppState>) -> Result<(), String> {
    let disc = state.discord.lock().map_err(|e| e.to_string())?;
    match disc.as_ref() {
        Some(d) if d.user_id == OWNER_DISCORD_ID => Ok(()),
        Some(_) => Err("Only the Clipify owner can change game restrictions.".into()),
        None => Err("Log in with Discord first".into()),
    }
}

#[tauri::command]
fn get_blocklist() -> Vec<String> {
    win::get_blocklist()
}

#[tauri::command]
fn set_blocklist(processes: Vec<String>, state: tauri::State<AppState>) -> Result<Vec<String>, String> {
    require_owner(&state)?;
    win::set_blocklist(processes);
    let list = win::get_blocklist();
    save_blocklist_to_disk(&list);
    Ok(list)
}

#[tauri::command]
fn reset_blocklist(state: tauri::State<AppState>) -> Result<Vec<String>, String> {
    require_owner(&state)?;
    win::set_blocklist(win::default_blocklist());
    let list = win::get_blocklist();
    save_blocklist_to_disk(&list);
    Ok(list)
}

pub fn run() {
    let shortcut = Shortcut::new(Some(Modifiers::empty()), Code::F8);
    let existing = load_session();
    load_blocklist_from_disk();
    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new().with_handler(|app, _, event| {
            if event.state() == ShortcutState::Pressed {
                let handle = app.clone();
                std::thread::spawn(move || { let _ = handle.emit("clip-save-requested", ()); });
            }
        }).build())
        .plugin(tauri_plugin_autostart::init(tauri_plugin_autostart::MacosLauncher::LaunchAgent, None))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(AppState {
            seconds: Mutex::new(30),
            recording: Mutex::new(false),
            discord: Mutex::new(existing),
            minecraft_links: Mutex::new(HashSet::new()),
        })
        .setup(move |app| {
            app.global_shortcut().register(shortcut)?;
            let _ = clips_dir();
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status, set_replay_duration, save_clip, set_startup, list_clips, list_game_windows,
            open_url, minecraft_request_link, discord_login, discord_logout, discord_friend_suggestions,
            get_blocklist, set_blocklist, reset_blocklist
        ])
        .run(tauri::generate_context!())
        .expect("Clipify failed to start");
}
