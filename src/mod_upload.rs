use crate::events::{LauncherEvent, LogLevel};
use crate::mods;
use std::fs;
use std::path::Path;

// The upload surface for Tauri will call this with raw bytes.
// This helper focuses on file IO + emitting log events.

#[allow(dead_code)]
pub(crate) fn upload_mod(
    root_dir: &Path,
    profile_id: &str,
    file_name: &str,
    bytes: &[u8],
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(), String> {
    let dest = mods::save_mod(root_dir, profile_id, file_name, bytes)?;
    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!("Mod zapisany: {}", dest.display()),
    });
    Ok(())
}

#[allow(dead_code)]
pub(crate) fn clear_mods(
    root_dir: &Path,
    profile_id: &str,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(), String> {
    let dir = mods::mods_dir(root_dir, profile_id);
    if !dir.exists() {
        return Ok(());
    }

    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if path.is_file() {
            let _ = fs::remove_file(&path);
        }
    }

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: "Zamiast wczytywać nowe: wyczyszczono folder mods".to_string(),
    });
    Ok(())
}
