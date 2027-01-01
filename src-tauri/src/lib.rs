mod config;
mod download;
mod events;
mod game_args;
mod launcher;
mod microsoft_auth;
mod mojang;
mod natives;
mod os;
mod profiles;

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::AppHandle;

static LAUNCH_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Serialize)]
struct LauncherDefaults {
    profileId: String,
    version: String,
    nick: String,
}

#[tauri::command(rename_all = "camelCase")]
fn get_launcher_defaults(app: AppHandle) -> Result<LauncherDefaults, String> {
    let root_dir = config::resolve_root_dir(&app)?;
    std::fs::create_dir_all(&root_dir).map_err(|e| e.to_string())?;
    let root_abs = std::fs::canonicalize(&root_dir).unwrap_or(root_dir);

    let (_launcher_cfg, profile_cfg, profile_id) =
        config::ensure_config_with_overrides(&root_abs, None, None, None)?;

    Ok(LauncherDefaults {
        profileId: profile_id,
        version: profile_cfg.version,
        nick: profile_cfg.username,
    })
}

#[tauri::command(rename_all = "camelCase")]
fn launch_minecraft(
    app: AppHandle,
    offline: bool,
    profile_id: String,
    version: String,
    nick: String,
) -> Result<(), String> {
    if LAUNCH_IN_PROGRESS.swap(true, Ordering::SeqCst) {
        return Err("Minecraft is already launching".to_string());
    }

    let root_dir = config::resolve_root_dir(&app)?;
    let root_abs = std::fs::canonicalize(&root_dir).unwrap_or(root_dir);

    std::thread::spawn(move || {
        let res = launcher::run(offline, root_abs, profile_id, version, nick);
        if let Err(e) = res {
            eprintln!("[nyxel-launcher] launch failed: {e}");
        }
        LAUNCH_IN_PROGRESS.store(false, Ordering::SeqCst);
    });

    Ok(())
}

pub fn run() -> Result<(), String> {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            get_launcher_defaults,
            launch_minecraft,
            profiles::list_profiles,
            profiles::update_profile,
            profiles::launch_profile,
            profiles::kill_profile,
            profiles::get_active_profile
        ])
        .plugin(tauri_plugin_log::Builder::new().build())
        .run(tauri::generate_context!())
        .map_err(|e| e.to_string())
}
