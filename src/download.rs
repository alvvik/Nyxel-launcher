use crate::events::{DownloadPhase, LauncherEvent, LogLevel};
use reqwest::blocking::Client;
use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

pub(crate) fn download_file(
    client: &Client,
    url: &str,
    dest: &Path,
    phase: DownloadPhase,
    cancel: &AtomicBool,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<bool, String> {
    if cancel.load(Ordering::Relaxed) {
        event_cb(LauncherEvent::Cancelled);
        return Err("cancelled".to_string());
    }

    if dest.exists() {
        event_cb(LauncherEvent::DownloadFinished {
            phase,
            file: dest.display().to_string(),
            skipped: true,
        });
        return Ok(true); // skipped
    }

    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent).map_err(|e| e.to_string())?;
    }

    let mut resp = client
        .get(url)
        .send()
        .map_err(|e| format!("HTTP request failed for {url}: {e}"))?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} dla {url}", resp.status()));
    }

    let total_bytes = resp.content_length();
    let tmp_path = dest.with_extension("part");

    // Ensure we don't overwrite some stale .part from a previous crash.
    let _ = fs::remove_file(&tmp_path);

    let mut file = File::create(&tmp_path).map_err(|e| e.to_string())?;

    event_cb(LauncherEvent::DownloadStarted {
        phase,
        file: dest.display().to_string(),
        url: url.to_string(),
    });

    let mut downloaded: u64 = 0;
    let mut buffer = vec![0u8; 64 * 1024];

    // Reduce event spam: emit progress every N bytes.
    let report_threshold: u64 = 256 * 1024;
    let mut last_reported: u64 = 0;

    loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = fs::remove_file(&tmp_path);
            event_cb(LauncherEvent::Cancelled);
            return Err("cancelled".to_string());
        }

        let n = resp.read(&mut buffer).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }

        file.write_all(&buffer[..n]).map_err(|e| e.to_string())?;
        downloaded += n as u64;

        let should_report = total_bytes.map(|t| downloaded == t).unwrap_or(false)
            || (downloaded.saturating_sub(last_reported) >= report_threshold);

        if should_report {
            event_cb(LauncherEvent::DownloadProgress {
                phase,
                file: dest.display().to_string(),
                downloaded_bytes: downloaded,
                total_bytes,
            });
            last_reported = downloaded;
        }
    }

    file.flush().map_err(|e| e.to_string())?;

    // Rename into final destination.
    fs::rename(&tmp_path, dest).map_err(|e| e.to_string())?;

    event_cb(LauncherEvent::DownloadFinished {
        phase,
        file: dest.display().to_string(),
        skipped: false,
    });

    Ok(false) // not skipped
}

#[allow(dead_code)]
pub(crate) fn emit_log(
    event_cb: &impl Fn(LauncherEvent),
    level: LogLevel,
    message: impl Into<String>,
) {
    event_cb(LauncherEvent::Log {
        level,
        message: message.into(),
    })
}
