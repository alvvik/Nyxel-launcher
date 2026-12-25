use crate::mojang::{LauncherConfig, ProfileConfig};
use crate::os::default_java_bin;
use serde::Serialize;
use std::fs;
use std::path::{Path, PathBuf};

pub(crate) fn resolve_root_dir() -> Result<PathBuf, String> {
    // Obsługa opcjonalnego argumentu: --data-dir <ścieżka>
    let args = std::env::args().skip(1).collect::<Vec<_>>();
    if args.first().map(String::as_str) == Some("--data-dir") {
        if let Some(custom) = args.get(1) {
            return Ok(PathBuf::from(custom));
        }
    }
    // Domyślnie jeden katalog główny obok binarki (z fallbackiem na bieżący katalog)
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(Path::to_path_buf))
        .unwrap_or_else(|| PathBuf::from("."));
    Ok(exe_dir.join("Nyxel-launcher-data"))
}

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

#[derive(Clone, Debug)]
#[allow(dead_code)]
pub(crate) struct ProfileSummary {
    pub profile_id: String,
    pub name: String,
    pub version: String,
    pub username: String,
    pub ram_mb: Option<u32>,
}

#[allow(dead_code)]
pub(crate) fn load_launcher_config(root_dir: &Path) -> Result<LauncherConfig, String> {
    let launcher_cfg_path = root_dir.join("launcher.json");
    if launcher_cfg_path.exists() {
        let raw = fs::read_to_string(&launcher_cfg_path).map_err(|e| e.to_string())?;
        return serde_json::from_str(&raw).map_err(|e| e.to_string());
    }

    let cfg = LauncherConfig {
        active_profile: "default".to_string(),
        default_ram_mb: 2048,
        java_bin: default_java_bin(),
    };
    write_json_atomic(&launcher_cfg_path, &cfg)?;
    Ok(cfg)
}

#[allow(dead_code)]
pub(crate) fn load_profile_config(
    root_dir: &Path,
    profile_id: &str,
    launcher_cfg: &LauncherConfig,
) -> Result<ProfileConfig, String> {
    let profile_dir = root_dir.join("profiles").join(profile_id);
    let profile_cfg_path = profile_dir.join("profile.json");

    if profile_cfg_path.exists() {
        let raw = fs::read_to_string(&profile_cfg_path).map_err(|e| e.to_string())?;
        return serde_json::from_str(&raw).map_err(|e| e.to_string());
    }

    let cfg = ProfileConfig {
        name: format!("Profil {profile_id}"),
        version: "1.21.4".to_string(),
        username: "Gracz".to_string(),
        ram_mb: Some(launcher_cfg.default_ram_mb),
        extra_jvm_args: Vec::new(),
    };

    write_json_atomic(&profile_cfg_path, &cfg)?;
    Ok(cfg)
}

#[allow(dead_code)]
pub(crate) fn list_profiles(root_dir: &Path) -> Result<Vec<ProfileSummary>, String> {
    let launcher_cfg = load_launcher_config(root_dir)?;
    let profiles_root = root_dir.join("profiles");

    let entries = if profiles_root.exists() {
        fs::read_dir(&profiles_root).map_err(|e| e.to_string())?
    } else {
        return Ok(Vec::new());
    };

    let mut out: Vec<ProfileSummary> = Vec::new();
    for entry in entries {
        let entry = entry.map_err(|e| e.to_string())?;
        let file_name = entry.file_name();
        let profile_id = file_name.to_string_lossy().to_string();
        if !entry.path().is_dir() {
            continue;
        }

        let profile_cfg = load_profile_config(root_dir, &profile_id, &launcher_cfg)?;
        out.push(ProfileSummary {
            profile_id,
            name: profile_cfg.name,
            version: profile_cfg.version,
            username: profile_cfg.username,
            ram_mb: profile_cfg.ram_mb,
        });
    }

    // Stable ordering for UI.
    out.sort_by(|a, b| a.profile_id.cmp(&b.profile_id));
    Ok(out)
}

#[allow(dead_code)]
pub(crate) fn get_active_profile_id(root_dir: &Path) -> Result<String, String> {
    let launcher_cfg = load_launcher_config(root_dir)?;
    Ok(launcher_cfg.active_profile)
}

#[allow(dead_code)]
pub(crate) fn set_active_profile_id(root_dir: &Path, profile_id: &str) -> Result<(), String> {
    let mut launcher_cfg = load_launcher_config(root_dir)?;
    launcher_cfg.active_profile = profile_id.to_string();
    let launcher_cfg_path = root_dir.join("launcher.json");
    write_json_atomic(&launcher_cfg_path, &launcher_cfg)
}

#[allow(dead_code)]
pub(crate) fn load_profile_summary(
    root_dir: &Path,
    profile_id: &str,
) -> Result<ProfileSummary, String> {
    let launcher_cfg = load_launcher_config(root_dir)?;
    let profile_cfg = load_profile_config(root_dir, profile_id, &launcher_cfg)?;
    Ok(ProfileSummary {
        profile_id: profile_id.to_string(),
        name: profile_cfg.name,
        version: profile_cfg.version,
        username: profile_cfg.username,
        ram_mb: profile_cfg.ram_mb,
    })
}

fn _avoid_unused_warning_for_profile_summary() {
    let _ = ProfileSummary {
        profile_id: String::new(),
        name: String::new(),
        version: String::new(),
        username: String::new(),
        ram_mb: None,
    };
}
