use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

use tauri::{AppHandle, Manager};


use crate::{config, launcher, mojang};

use std::sync::atomic::{AtomicBool, Ordering};

static LAUNCH_PROFILE_IN_PROGRESS: AtomicBool = AtomicBool::new(false);


fn app_data_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    Ok(app_data_dir)
}

fn read_profile_config(profile_json_path: &std::path::Path) -> Result<mojang::ProfileConfig, String> {
    let raw = fs::read_to_string(profile_json_path).map_err(|e| e.to_string())?;
    serde_json::from_str(&raw).map_err(|e| e.to_string())
}

fn profile_config_path(app: &AppHandle, id: &str) -> Result<PathBuf, String> {
    Ok(app_data_dir(app)?.join("profiles").join(id).join("profile.json"))
}


fn latest_release_version() -> Result<String, String> {
    let client = reqwest::blocking::Client::new();
    let manifest: serde_json::Value = client
        .get(mojang::MANIFEST_URL)
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let release = manifest
        .get("latest")
        .and_then(|v| v.get("release"))
        .and_then(|v| v.as_str())
        .ok_or_else(|| "Could not parse latest.release from Mojang manifest".to_string())?;

    Ok(release.to_string())
}

fn fallback_loader() -> String {
    "fabric".to_string()
}

fn profiles_root(app: &AppHandle) -> Result<PathBuf, String> {
    let app_data_dir = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    Ok(app_data_dir.join("profiles"))
}

fn count_mod_jars(profile_dir: &PathBuf) -> u32 {
    let mods_dir = profile_dir.join("mods");
    if !mods_dir.exists() {
        return 0;
    }

    let mut count = 0;
    let entries = match fs::read_dir(mods_dir) {
        Ok(e) => e,
        Err(_) => return 0,
    };

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(_) => continue,
        };

        let path = entry.path();
        if !path.is_file() {
            continue;
        }

        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("");
        if ext.eq_ignore_ascii_case("jar") {
            count += 1;
        }
    }

    count
}

fn ensure_default_profile_exists(default_dir: &PathBuf) -> Result<(), String> {
    let profile_json_path = default_dir.join("profile.json");
    if profile_json_path.exists() {
        return Ok(());
    }

    let latest_version = latest_release_version()
        .unwrap_or_else(|_| "1.21.4".to_string());

    fs::create_dir_all(default_dir).map_err(|e| e.to_string())?;

    // Keep minimal fields required by `mojang::ProfileConfig` parsing.
    let value = serde_json::json!({
        "name": "Default",
        "version": latest_version,
        "username": "Gracz",
        "loader": "fabric",
        "extra_jvm_args": []
    });

    config::write_json_atomic(&profile_json_path, &value)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Modpack {
    pub id: String,
    pub name: String,
    pub version: String,
    pub loader: String,
    pub mod_count: u32,
}

#[derive(Debug, Deserialize)]
struct ProfileJsonMinimal {
    pub name: String,
    pub version: String,

    #[serde(default = "fallback_loader")]
    pub loader: String,
}

#[tauri::command]
pub fn list_profiles(app: AppHandle) -> Result<Vec<Modpack>, String> {
    let profiles_dir = profiles_root(&app)?;

    // Create default profile.json only once, when it doesn't exist.
    let default_dir = profiles_dir.join("default");
    ensure_default_profile_exists(&default_dir)?;

    if !profiles_dir.exists() {
        return Ok(Vec::new());
    }

    let entries = fs::read_dir(&profiles_dir).map_err(|e| e.to_string())?;

    let mut out: Vec<Modpack> = Vec::new();

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                log::warn!("[nyxel-launcher] profiles entry error: {e}");
                continue;
            }
        };

        let path = entry.path();
        if !path.is_dir() {
            continue;
        }

        let id = entry.file_name().to_string_lossy().to_string();
        let profile_json_path = path.join("profile.json");

        let raw = match fs::read_to_string(&profile_json_path) {
            Ok(r) => r,
            Err(e) => {
                log::warn!(
                    "[nyxel-launcher] missing/unreadable profile.json for profile '{id}': {e}"
                );
                continue;
            }
        };

        let manifest: ProfileJsonMinimal = match serde_json::from_str(&raw) {
            Ok(m) => m,
            Err(e) => {
                log::warn!(
                    "[nyxel-launcher] invalid profile.json for profile '{id}': {e}"
                );
                continue;
            }
        };

        let mod_count = count_mod_jars(&path);

        out.push(Modpack {
            id,
            name: manifest.name,
            version: manifest.version,
            loader: manifest.loader,
            mod_count,
        });
    }

    out.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(out)
}

#[tauri::command]
pub async fn launch_profile(
    app: AppHandle,
    id: String,
    offline: bool,
    nick: String,
) -> Result<(), String> {
    if LAUNCH_PROFILE_IN_PROGRESS.swap(true, Ordering::SeqCst) {
        return Err("Minecraft is already launching".to_string());
    }

    let profile_dir = profiles_root(&app)?.join(&id);
    let profile_json_path = profile_dir.join("profile.json");

    if !profile_json_path.exists() {
        LAUNCH_PROFILE_IN_PROGRESS.store(false, Ordering::SeqCst);
        return Err(format!("profile.json not found for profile '{id}'"));
    }

    let raw = fs::read_to_string(&profile_json_path).map_err(|e| e.to_string())?;
    let cfg: mojang::ProfileConfig = serde_json::from_str(&raw).map_err(|e| e.to_string())?;

    let version = cfg.version.clone();
    let nick = if offline {
        nick
    } else {
        cfg.username.clone()
    };

    let root_dir = config::resolve_root_dir(&app)?;
    let root_abs = std::fs::canonicalize(&root_dir).unwrap_or(root_dir);

    std::thread::spawn(move || {
        struct LaunchProfileStateReset;
        impl Drop for LaunchProfileStateReset {
            fn drop(&mut self) {
                // Must not panic: if the launcher panics, we still need to
                // release the "already launching" guard so the UI can recover.
                LAUNCH_PROFILE_IN_PROGRESS.store(false, Ordering::SeqCst);
            }
        }

        let _reset_guard = LaunchProfileStateReset;

        let res = launcher::run(offline, root_abs, id, version, nick);
        if let Err(e) = res {
            eprintln!("[nyxel-launcher] launch_profile failed: {e}");
        }
        // reset guard handles state clearing even on panic.
    });

    Ok(())
}

#[tauri::command]
pub fn kill_profile() -> Result<(), String> {
    launcher::kill_game()
}

#[tauri::command]
pub fn get_active_profile() -> Result<Option<String>, String> {
    Ok(launcher::get_game_profile_id())
}

#[tauri::command]
pub fn update_profile(
    app: AppHandle,
    id: String,
    name: String,
) -> Result<Modpack, String> {
    let profile_dir = profiles_root(&app)?.join(&id);

    if !profile_dir.exists() {
        return Err(format!("Profile '{id}' not found"));
    }

    let profile_json_path = profile_dir.join("profile.json");

    let raw = fs::read_to_string(&profile_json_path).map_err(|e| e.to_string())?;
    let mut value: serde_json::Value = serde_json::from_str(&raw).map_err(|e| e.to_string())?;

    let obj = value
        .as_object_mut()
        .ok_or_else(|| "profile.json must be a JSON object".to_string())?;

    obj.insert("name".to_string(), serde_json::Value::String(name.clone()));

    // Keep existing version/loader from profile.json — only `name` is editable.
    let manifest: ProfileJsonMinimal = serde_json::from_value(value.clone())
        .map_err(|e| e.to_string())?;

    config::write_json_atomic(&profile_json_path, &value)?;

    let mod_count = count_mod_jars(&profile_dir);

    Ok(Modpack {
        id,
        name,
        loader: manifest.loader,
        version: manifest.version,
        mod_count,
    })
}
