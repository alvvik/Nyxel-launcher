use crate::events::{LauncherEvent, LogLevel};
use crate::mojang::{AssetIndex, VersionJson};

use reqwest::blocking::Client;
use sha1::{Digest, Sha1};
use std::collections::HashMap;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};

const RESOURCES_BASE_URL: &str = "https://resources.download.minecraft.net";
const ASSET_DOWNLOAD_CONCURRENCY: usize = 8;
const ASSET_DOWNLOAD_RETRIES: usize = 3;

#[derive(Debug, serde::Deserialize)]
struct AssetIndexFile {
    objects: HashMap<String, AssetIndexObject>,
}

#[derive(Debug, serde::Deserialize)]
struct AssetIndexObject {
    hash: String,
    size: u64,
}

#[derive(Debug)]
struct AssetObjectTask {
    hash: String,
    expected_size: u64,
    dest_path: PathBuf,
    url: String,
}

#[allow(dead_code)]

fn sha1_file_hex(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| e.to_string())?;

    let mut hasher = Sha1::new();
    let mut buf = vec![0u8; 256 * 1024];

    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }

    Ok(format!("{:x}", hasher.finalize()))
}

fn verify_asset_object(path: &Path, expected_size: u64, expected_sha1: &str) -> bool {
    let meta = match path.metadata() {
        Ok(m) => m,
        Err(_) => return false,
    };

    if meta.len() != expected_size {
        return false;
    }

    let actual_sha1 = match sha1_file_hex(path) {
        Ok(s) => s,
        Err(_) => return false,
    };

    actual_sha1.eq_ignore_ascii_case(expected_sha1)
}

fn download_asset_index(
    client: &Client,
    cancel: &AtomicBool,
    url: &str,
    dest: &Path,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        event_cb(LauncherEvent::Log {
            level: LogLevel::Warn,
            message: "cancelled while downloading asset index".to_string(),
        });
        return Err("cancelled".to_string());
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let tmp_path = dest.with_extension("json.part");
    let _ = fs::remove_file(&tmp_path);

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!("Downloading asset index: {url}"),
    });

    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("HTTP request failed for {url}: {e}"))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {} dla {url}", resp.status()));
    }

    let mut file = File::create(&tmp_path).map_err(|e| e.to_string())?;
    let mut buf = [0u8; 256 * 1024];

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&tmp_path);
            return Err("cancelled".to_string());
        }

        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }

        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
    }

    file.flush().map_err(|e| e.to_string())?;
    fs::rename(&tmp_path, dest).map_err(|e| e.to_string())?;
    Ok(())
}

fn download_asset_object_verified(
    client: &Client,
    cancel: &AtomicBool,
    task: &AssetObjectTask,
) -> Result<(), String> {
    let tmp_path = task.dest_path.with_extension("bin.part");
    let _ = fs::remove_file(&tmp_path);

    let mut resp = client
        .get(&task.url)
        .send()
        .map_err(|e| format!("HTTP request failed for {}: {e}", task.url))?;

    if !resp.status().is_success() {
        return Err(format!("HTTP {} for {}", resp.status(), task.url));
    }

    if let Some(parent) = task.dest_path.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut file = File::create(&tmp_path).map_err(|e| e.to_string())?;

    let mut hasher = Sha1::new();
    let mut downloaded: u64 = 0;
    let mut buf = vec![0u8; 64 * 1024];

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&tmp_path);
            return Err("cancelled".to_string());
        }

        let n = resp.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }

        file.write_all(&buf[..n]).map_err(|e| e.to_string())?;
        hasher.update(&buf[..n]);
        downloaded += n as u64;
    }

    file.flush().map_err(|e| e.to_string())?;

    let sha1_hex = format!("{:x}", hasher.finalize());

    if downloaded != task.expected_size {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "asset size mismatch for {}: expected {}, got {}",
            task.hash, task.expected_size, downloaded
        ));
    }

    if !sha1_hex.eq_ignore_ascii_case(&task.hash) {
        let _ = fs::remove_file(&tmp_path);
        return Err(format!(
            "asset sha1 mismatch for {}: expected {}, got {}",
            task.hash, task.hash, sha1_hex
        ));
    }

    // On Windows, rename() may fail if destination exists.
    let _ = fs::remove_file(&task.dest_path);
    fs::rename(&tmp_path, &task.dest_path).map_err(|e| e.to_string())?;
    Ok(())
}

fn build_asset_object_tasks(
    assets_dir: &Path,
    _index: &AssetIndex,
    asset_index_file: &AssetIndexFile,
) -> Vec<AssetObjectTask> {
    let mut by_hash: HashMap<String, u64> = HashMap::new();
    for obj in asset_index_file.objects.values() {
        // If duplicates exist, trust the first size.
        by_hash.entry(obj.hash.clone()).or_insert(obj.size);
    }

    let mut tasks = Vec::with_capacity(by_hash.len());
    for (hash, expected_size) in by_hash {
        let prefix = &hash[..2];
        let dest_path = assets_dir
            .join("objects")
            .join(prefix)
            .join(&hash);

        let url = format!(
            "{}/{}/{}",
            RESOURCES_BASE_URL,
            prefix,
            hash
        );

        tasks.push(AssetObjectTask {
            hash,
            expected_size,
            dest_path,
            url,
        });
    }

    tasks
}

fn verify_or_collect_missing_tasks(
    tasks: Vec<AssetObjectTask>,
) -> (Vec<AssetObjectTask>, usize) {
    let mut missing = Vec::new();
    let mut ok = 0usize;

    for task in tasks {
        if verify_asset_object(&task.dest_path, task.expected_size, &task.hash) {
            ok += 1;
        } else {
            missing.push(task);
        }
    }

    (missing, ok)
}

pub(crate) fn ensure_assets_for_version(
    client: &Client,
    cancel: &AtomicBool,
    _auth_offline: bool,
    assets_dir: &Path,
    ver: &VersionJson,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(), String> {
    let asset_index = match ver.asset_index.as_ref() {
        Some(a) => a,
        None => {
            event_cb(LauncherEvent::Log {
                level: LogLevel::Warn,
                message: "No assetIndex in version manifest; skipping assets repair".to_string(),
            });
            return Ok(());
        }
    };

    let index_download_url = if let Some(url) = asset_index.url.as_ref() {
        url.clone()
    } else if let Some(sha1) = asset_index.sha1.as_ref() {
        if sha1.len() >= 2 {
            format!(
                "{}/{}/{}",
                RESOURCES_BASE_URL,
                &sha1[..2],
                sha1
            )
        } else {
            return Err("assetIndex.sha1 is unexpectedly short".to_string());
        }
    } else {
        return Err("assetIndex is missing both url and sha1".to_string());
    };

    fs::create_dir_all(assets_dir.join("indexes")).map_err(|e| e.to_string())?;
    fs::create_dir_all(assets_dir.join("objects")).map_err(|e| e.to_string())?;

    let index_dest = assets_dir
        .join("indexes")
        .join(format!("{}.json", asset_index.id));

    let asset_index_file: AssetIndexFile = if index_dest.exists() {
        let meta = fs::metadata(&index_dest).map_err(|e| e.to_string())?;

        // If sha1/size are present, validate the cached index.
        if let Some(expected_size) = asset_index.size {
            if meta.len() != expected_size {
                let _ = fs::remove_file(&index_dest);
            }
        }

        if let Some(expected_sha1) = asset_index.sha1.as_ref() {
            // Re-check only if file still exists (it may have been removed above).
            if index_dest.exists() {
                let actual = sha1_file_hex(&index_dest).map_err(|e| e.to_string())?;
                if !actual.eq_ignore_ascii_case(expected_sha1) {
                    let _ = fs::remove_file(&index_dest);
                }
            }
        }

        // Parse (or re-download if parse fails / cache was removed).
        if index_dest.exists() {
            let raw = fs::read_to_string(&index_dest).map_err(|e| e.to_string())?;
            match serde_json::from_str::<AssetIndexFile>(&raw) {
                Ok(v) => v,
                Err(_) => {
                    let _ = fs::remove_file(&index_dest);
                    // Cache is present but invalid: try to download again.
                    // If that fails, we'll surface a clear "likely no network" error below.
                    download_asset_index(client, cancel, &index_download_url, &index_dest, event_cb).map_err(|e| {
                        format!(
                            "Failed to re-download assetIndex.json (index='{}') at {}. Error: {} (likely no network)",
                            asset_index.id,
                            index_dest.display(),
                            e
                        )
                    })?;
                    let raw = fs::read_to_string(&index_dest).map_err(|e| e.to_string())?;
                    serde_json::from_str::<AssetIndexFile>(&raw).map_err(|e| e.to_string())?
                }
            }
        } else {
            // Cache exists but doesn't validate against expected sha1/size.
            // Try re-downloading (authentication "offline" must not block network assets).
            download_asset_index(client, cancel, &index_download_url, &index_dest, event_cb).map_err(|e| {
                format!(
                    "Failed to download assetIndex.json (index='{}') at {}. Error: {} (likely no network)",
                    asset_index.id,
                    index_dest.display(),
                    e
                )
            })?;
            let raw = fs::read_to_string(&index_dest).map_err(|e| e.to_string())?;
            serde_json::from_str::<AssetIndexFile>(&raw).map_err(|e| e.to_string())?
        }
    } else {
        // Missing assetIndex in cache: try downloading.
        download_asset_index(client, cancel, &index_download_url, &index_dest, event_cb)
            .map_err(|e| {
                format!(
                    "Missing assetIndex.json for index='{}' at {}. Failed to download (likely no network): {}",
                    asset_index.id,
                    index_dest.display(),
                    e
                )
            })?;

        let raw = fs::read_to_string(&index_dest).map_err(|e| e.to_string())?;
        serde_json::from_str::<AssetIndexFile>(&raw).map_err(|e| e.to_string())?
    };


    let all_tasks = build_asset_object_tasks(assets_dir, asset_index, &asset_index_file);
    let total = all_tasks.len();

    let (missing, ok) = verify_or_collect_missing_tasks(all_tasks);

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!(
            "Assets check for index {}: ok {ok}/{total}, missing/invalid {}",
            asset_index.id,
            missing.len()
        ),
    });

    if missing.is_empty() {
        return Ok(());
    }

    // Authentication "offline" (non-premium) must not prevent asset downloads.
    // We only fail if downloads/retries still can't repair missing assets.

    // Concurrent downloads with bounded workers.
    let tasks = Arc::new(Mutex::new(missing));
    let success = Arc::new(AtomicUsize::new(0));
    let failed = Arc::new(AtomicUsize::new(0));
    let errors: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));

    std::thread::scope(|scope| {
        for _ in 0..ASSET_DOWNLOAD_CONCURRENCY {
            let tasks = Arc::clone(&tasks);
            let success = Arc::clone(&success);
            let failed = Arc::clone(&failed);
            let errors = Arc::clone(&errors);
            let client = client.clone();

            scope.spawn(move || {
                loop {
                    if cancel.load(Ordering::Relaxed) {
                        break;
                    }

                    let task_opt = {
                        let mut guard = tasks.lock().unwrap();
                        guard.pop()
                    };

                    let Some(task) = task_opt else {
                        break;
                    };

                    let mut last_err: Option<String> = None;
                    for attempt in 1..=ASSET_DOWNLOAD_RETRIES {
                        if cancel.load(Ordering::Relaxed) {
                            last_err = Some("cancelled".to_string());
                            break;
                        }

                        match download_asset_object_verified(&client, cancel, &task) {
                            Ok(()) => {
                                success.fetch_add(1, Ordering::Relaxed);
                                last_err = None;
                                break;
                            }
                            Err(e) => {
                                last_err = Some(format!("attempt {attempt}: {e}"));
                            }
                        }
                    }

                    if let Some(e) = last_err {
                        failed.fetch_add(1, Ordering::Relaxed);
                        errors.lock().unwrap().push(format!("{}: {}", task.hash, e));
                    }
                }
            });
        }
    });

    let ok_count = success.load(Ordering::Relaxed);
    let fail_count = failed.load(Ordering::Relaxed);

    event_cb(LauncherEvent::Log {
        level: if fail_count == 0 {
            LogLevel::Info
        } else {
            LogLevel::Error
        },
        message: format!(
            "Assets repair for index {} finished: downloaded {ok_count}/{missing_len}, failed {fail_count}",
            asset_index.id,
            missing_len = ok_count + fail_count
        ),
    });

    if fail_count > 0 {
        let mut err_guard = errors.lock().unwrap();
        err_guard.truncate(5);

        let extra = if errors.lock().unwrap().len() > 5 {
            " (truncated)".to_string()
        } else {
            "".to_string()
        };

        let preview = err_guard.join("; ");
        return Err(format!(
            "Failed to repair {} asset objects. Examples: {preview}{extra}",
            fail_count
        ));
    }

    Ok(())
}
