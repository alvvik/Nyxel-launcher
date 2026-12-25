use std::fs;
use std::path::{Path, PathBuf};

// Utilities for uploading/listing Fabric/Forge mods (simple `mods/` folder).
//
// Notes:
// - This launcher already sets the game's working directory to
//   `profiles/<profile_id>/game`.
// - Minecraft convention: mods are loaded from `game/mods/`.

#[allow(dead_code)]
pub(crate) fn mods_dir(root_dir: &Path, profile_id: &str) -> PathBuf {
    root_dir
        .join("profiles")
        .join(profile_id)
        .join("game")
        .join("mods")
}

#[allow(dead_code)]
pub(crate) fn ensure_mods_dir(root_dir: &Path, profile_id: &str) -> Result<PathBuf, String> {
    let dir = mods_dir(root_dir, profile_id);
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    Ok(dir)
}

fn sanitize_filename(file_name: &str) -> Result<String, String> {
    let name = Path::new(file_name)
        .file_name()
        .ok_or_else(|| "Invalid filename".to_string())?;

    let name_str = name.to_string_lossy();
    if name_str.is_empty() {
        return Err("Invalid filename".to_string());
    }

    // Prevent accidental traversal via weird separators (belt & suspenders).
    if name_str.contains('/') || name_str.contains('\\') {
        return Err("Invalid filename".to_string());
    }

    Ok(name_str.into_owned())
}

#[allow(dead_code)]
pub(crate) fn save_mod(
    root_dir: &Path,
    profile_id: &str,
    file_name: &str,
    bytes: &[u8],
) -> Result<PathBuf, String> {
    let dir = ensure_mods_dir(root_dir, profile_id)?;
    let safe_name = sanitize_filename(file_name)?;
    let dest = dir.join(&safe_name);

    fs::write(&dest, bytes).map_err(|e| e.to_string())?;
    Ok(dest)
}

#[allow(dead_code)]
pub(crate) fn list_mods(root_dir: &Path, profile_id: &str) -> Result<Vec<String>, String> {
    let dir = mods_dir(root_dir, profile_id);
    if !dir.exists() {
        return Ok(Vec::new());
    }

    let mut out: Vec<String> = Vec::new();
    for entry in fs::read_dir(&dir).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        if let Some(name) = path.file_name() {
            out.push(name.to_string_lossy().to_string());
        }
    }

    out.sort();
    Ok(out)
}
