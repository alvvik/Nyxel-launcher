mod config;
mod download;
mod events;
mod game_args;
mod launcher;
mod assets;
mod microsoft_auth;
mod mojang;
mod natives;
mod os;
mod profiles;

use std::sync::atomic::{AtomicBool, Ordering};

use serde::Serialize;
use tauri::AppHandle;


#[derive(Debug, Serialize)]
struct MemoryUpdateInput {
    xmsMb: u32,
    ramMb: u32,
}

static LAUNCH_IN_PROGRESS: AtomicBool = AtomicBool::new(false);

#[derive(Debug, Serialize)]
struct LauncherDefaults {
    profileId: String,
    version: String,
    nick: String,
    xmsMb: u32,
    ramMb: u32,
}

#[tauri::command(rename_all = "camelCase")]
fn get_launcher_defaults(app: AppHandle) -> Result<LauncherDefaults, String> {
    let root_dir = config::resolve_root_dir(&app)?;
    std::fs::create_dir_all(&root_dir).map_err(|e| e.to_string())?;
    let root_abs = std::fs::canonicalize(&root_dir).unwrap_or(root_dir);

    let (launcher_cfg, profile_cfg, profile_id) =
        config::ensure_config_with_overrides(&root_abs, None, None, None)?;

    Ok(LauncherDefaults {
        profileId: profile_id,
        version: profile_cfg.version,
        nick: profile_cfg.username,
        xmsMb: launcher_cfg.default_xms_mb,
        ramMb: launcher_cfg.default_ram_mb,
    })
}

#[tauri::command(rename_all = "camelCase")]
fn update_launcher_memory(
    app: AppHandle,
    xms_mb: u32,
    ram_mb: u32,
) -> Result<(), String> {
    let root_dir = config::resolve_root_dir(&app)?;
    std::fs::create_dir_all(&root_dir).map_err(|e| e.to_string())?;

    let launcher_cfg_path = root_dir.join("launcher.json");

    let mut launcher_cfg = if launcher_cfg_path.exists() {
        let raw = std::fs::read_to_string(&launcher_cfg_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    } else {
        crate::mojang::LauncherConfig {
            active_profile: "default".to_string(),
            default_ram_mb: ram_mb,
            default_xms_mb: xms_mb,
            java_bin: crate::os::default_java_bin(),
        }
    };

    launcher_cfg.default_xms_mb = xms_mb;
    launcher_cfg.default_ram_mb = ram_mb;

    config::write_json_atomic(&launcher_cfg_path, &launcher_cfg)?;
    Ok(())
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
            update_launcher_memory,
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
