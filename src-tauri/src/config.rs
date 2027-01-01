use crate::mojang::{LauncherConfig, ProfileConfig};
use crate::os::default_java_bin;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

use tauri::{AppHandle, Manager};

/// Returns a writable root directory for all launcher data.
///
/// Important for AppImage/Flatpak: never write next to the executable/AppImage mount.
pub(crate) fn resolve_root_dir(app: &AppHandle) -> Result<PathBuf, String> {
    let base = app
        .path()
        .app_data_dir()
        .map_err(|e| e.to_string())?;

    Ok(base)
}

/// Backwards-compatible helper for code paths that already have a root dir.
/// (Kept to avoid changing unrelated function signatures.)
#[allow(dead_code)]
// NOTE: The previous implementation used `std::env::current_exe()` and wrote
// into a directory next to the executable. That breaks for AppImage because the
// mount is read-only at runtime.

// NOTE: The previous implementation used `std::env::current_exe()` and wrote
// into a directory next to the executable. That breaks for AppImage because the
// mount is read-only at runtime.

pub(crate) fn write_json_atomic<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }
    let tmp_path = path.with_extension("json.tmp");
    let data = serde_json::to_string_pretty(value).map_err(|e| e.to_string())?;
    fs::write(&tmp_path, data).map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, path).map_err(|e| e.to_string())?;
    Ok(())
}

pub(crate) fn ensure_default_config(
    root_dir: &Path,
) -> Result<(LauncherConfig, ProfileConfig, String), String> {
    let launcher_cfg_path = root_dir.join("launcher.json");
    let launcher_cfg = if launcher_cfg_path.exists() {
        let raw = fs::read_to_string(&launcher_cfg_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    } else {
        let cfg = LauncherConfig {
            active_profile: "default".to_string(),
            default_ram_mb: 2048,
            default_xms_mb: 2048,
            java_bin: default_java_bin(),
        };
        write_json_atomic(&launcher_cfg_path, &cfg)?;
        cfg
    };

    // Opcjonalne nadpisanie profilu przez argumenty: [profil] [wersja] [nick]
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut pos = Vec::new();
    let mut i = 0;
    while i < args.len() {
        if args[i] == "--data-dir" {
            i += 2;
            continue;
        }
        if args[i] == "--offline" {
            i += 1;
            continue;
        }
        pos.push(args[i].as_str());
        i += 1;
    }

    let profile_id = pos
        .first()
        .copied()
        .unwrap_or(launcher_cfg.active_profile.as_str())
        .to_string();
    let profile_dir = root_dir.join("profiles").join(&profile_id);
    let profile_cfg_path = profile_dir.join("profile.json");

    let mut profile_cfg = if profile_cfg_path.exists() {
        let raw = fs::read_to_string(&profile_cfg_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    } else {
        let cfg = ProfileConfig {
            name: format!("Profil {profile_id}"),
            version: "1.21.4".to_string(),
            username: "Gracz".to_string(),
            ram_mb: Some(launcher_cfg.default_ram_mb),
            extra_jvm_args: Vec::new(),
            loader: "fabric".to_string(),
            loader_main_class: None,
        };
        write_json_atomic(&profile_cfg_path, &cfg)?;
        cfg
    };

    if let Some(ver_override) = pos.get(1) {
        profile_cfg.version = (*ver_override).to_string();
    }
    if let Some(nick_override) = pos.get(2) {
        profile_cfg.username = (*nick_override).to_string();
    }

    Ok((launcher_cfg, profile_cfg, profile_id))
}

pub(crate) fn ensure_config_with_overrides(
    root_dir: &Path,
    profile_id_override: Option<String>,
    version_override: Option<String>,
    username_override: Option<String>,
) -> Result<(LauncherConfig, ProfileConfig, String), String> {
    let launcher_cfg_path = root_dir.join("launcher.json");
    let launcher_cfg = if launcher_cfg_path.exists() {
        let raw = fs::read_to_string(&launcher_cfg_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    } else {
        let cfg = LauncherConfig {
            active_profile: "default".to_string(),
            default_ram_mb: 2048,
            default_xms_mb: 2048,
            java_bin: default_java_bin(),
        };
        write_json_atomic(&launcher_cfg_path, &cfg)?;
        cfg
    };

    let profile_id = profile_id_override
        .unwrap_or_else(|| launcher_cfg.active_profile.clone());

    let profile_dir = root_dir.join("profiles").join(&profile_id);
    let profile_cfg_path = profile_dir.join("profile.json");

    let mut profile_cfg = if profile_cfg_path.exists() {
        let raw = fs::read_to_string(&profile_cfg_path).map_err(|e| e.to_string())?;
        serde_json::from_str(&raw).map_err(|e| e.to_string())?
    } else {
        let cfg = ProfileConfig {
            name: format!("Profil {profile_id}"),
            version: "1.21.4".to_string(),
            username: "Gracz".to_string(),
            ram_mb: Some(launcher_cfg.default_ram_mb),
            extra_jvm_args: Vec::new(),
            loader: "fabric".to_string(),
            loader_main_class: None,
        };
        write_json_atomic(&profile_cfg_path, &cfg)?;
        cfg
    };

    if let Some(ver_override) = version_override {
        profile_cfg.version = ver_override;
    }
    if let Some(username_override) = username_override {
        profile_cfg.username = username_override;
    }

    Ok((launcher_cfg, profile_cfg, profile_id))
}
