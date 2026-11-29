use serde::Serialize;
use std::sync::Mutex;
use tauri::Emitter;
use tauri_plugin_global_shortcut::{Code, GlobalShortcutExt, Modifiers, Shortcut, ShortcutState};

#[derive(Default)]
struct State {
    seconds: Mutex<u16>,
}

#[derive(Serialize)]
struct Status {
    recording: bool,
    game: Option<String>,
    window_title: Option<String>,
    replay_seconds: u16,
}

#[tauri::command]
fn get_status(state: tauri::State<State>) -> Status {
    Status {
        recording: false,
        game: None,
        window_title: None,
        replay_seconds: *state.seconds.lock().unwrap(),
    }
}

#[tauri::command]
fn set_replay_duration(seconds: u16, state: tauri::State<State>) -> Result<(), String> {
    if ![30, 60, 120].contains(&seconds) {
        return Err("Use 30, 60, or 120 seconds".into());
    }
    *state.seconds.lock().map_err(|e| e.to_string())? = seconds;
    Ok(())
}

#[tauri::command]
fn save_clip(app: tauri::AppHandle) -> Result<(), String> {
    app.emit("clip-save-requested", ())
        .map_err(|e| e.to_string())
}

#[tauri::command]
fn set_startup(_enabled: bool) -> Result<(), String> {
    Ok(())
}

pub fn run() {
    let shortcut = Shortcut::new(Some(Modifiers::empty()), Code::F8);

    tauri::Builder::default()
        .plugin(tauri_plugin_global_shortcut::Builder::new()
            .with_handler(|app, _, event| {
                if event.state() == ShortcutState::Pressed {
                    let _ = app.emit("clip-save-requested", ());
                }
            })
            .build())
        .plugin(tauri_plugin_autostart::init(
            tauri_plugin_autostart::MacosLauncher::LaunchAgent,
            None,
        ))
        .plugin(tauri_plugin_updater::Builder::new().build())
        .manage(State {
            seconds: Mutex::new(60),
        })
        .setup(move |app| {
            app.global_shortcut().register(shortcut)?;
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_status,
            set_replay_duration,
            save_clip,
            set_startup
        ])
        .run(tauri::generate_context!())
        .expect("Clipify failed to start");
}
