use crate::config::{ensure_default_config, resolve_root_dir};
use crate::download::download_file;
use crate::events::{DownloadPhase, LauncherEvent, LogLevel};
use crate::game_args::{offline_uuid, resolve_game_args};
use crate::mojang::MANIFEST_URL;
use crate::mojang::{Manifest, VersionJson};
use crate::natives::extract_natives;
use crate::os::{
    classifier_matches_current_os, classpath_separator, current_os_name, default_java_bin,
    library_allowed_on_current_os,
};

use std::collections::HashSet;
use std::fs;
use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;

pub(crate) fn run() -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    run_with_events(&cancel, &|ev| match ev {
        LauncherEvent::Log { message, .. } => println!("{message}"),
        LauncherEvent::StepChanged { step, total, title } => {
            println!("[{step}/{total}] {title}...");
        }
        _ => {}
    })
}

pub(crate) fn run_with_events(
    cancel: &AtomicBool,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(), String> {
    let root_dir = resolve_root_dir()?;
    fs::create_dir_all(&root_dir).map_err(|e| e.to_string())?;
    let root_abs = fs::canonicalize(&root_dir).unwrap_or(root_dir);

    let (launcher_cfg, profile_cfg, profile_id) = ensure_default_config(&root_abs)?;
    let uuid = offline_uuid(&profile_cfg.username);

    let shared_dir = root_abs.join("shared");
    let libs_dir = shared_dir.join("libraries");
    let assets_dir = shared_dir.join("assets");
    let versions_dir = shared_dir.join("versions");

    let profile_dir = root_abs.join("profiles").join(&profile_id);
    let game_dir = profile_dir.join("game");
    let natives_dir = profile_dir.join("natives");

    fs::create_dir_all(&libs_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&game_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&natives_dir).map_err(|e| e.to_string())?;

    let client = reqwest::blocking::Client::new();

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!(
            "[Nyxel-launcher] Profil: {} | Wersja: {} | Nick: {} | OS: {}",
            profile_cfg.name,
            profile_cfg.version,
            profile_cfg.username,
            current_os_name()
        ),
    });

    event_cb(LauncherEvent::StepChanged {
        step: 1,
        total: 4,
        title: "Pobieranie manifestu",
    });

    if cancel.load(Ordering::Relaxed) {
        event_cb(LauncherEvent::Cancelled);
        return Err("cancelled".to_string());
    }

    let manifest: Manifest = client
        .get(MANIFEST_URL)
        .send()
        .map_err(|e| e.to_string())?
        .json()
        .map_err(|e| e.to_string())?;

    let entry = manifest
        .versions
        .iter()
        .find(|v| v.id == profile_cfg.version)
        .ok_or_else(|| format!("Nie znaleziono wersji {}", profile_cfg.version))?;

    let ver_json_path = versions_dir
        .join(&profile_cfg.version)
        .join(format!("{}.json", profile_cfg.version));

    download_file(
        &client,
        &entry.url,
        &ver_json_path,
        DownloadPhase::VersionJson,
        cancel,
        event_cb,
    )?;

    let ver_raw = fs::read_to_string(&ver_json_path).map_err(|e| e.to_string())?;
    let ver: VersionJson = serde_json::from_str(&ver_raw).map_err(|e| e.to_string())?;

    event_cb(LauncherEvent::StepChanged {
        step: 2,
        total: 4,
        title: "Pobieranie client.jar",
    });

    let client_jar = versions_dir.join(&profile_cfg.version).join("client.jar");
    download_file(
        &client,
        &ver.downloads.client.url,
        &client_jar,
        DownloadPhase::ClientJar,
        cancel,
        event_cb,
    )?;

    event_cb(LauncherEvent::StepChanged {
        step: 3,
        total: 4,
        title: "Pobieranie bibliotek i natywów",
    });

    let mut classpath: Vec<String> = Vec::new();
    let mut seen_paths: HashSet<PathBuf> = HashSet::new();

    for lib in &ver.libraries {
        if !library_allowed_on_current_os(&lib.rules) {
            continue;
        }
        let Some(downloads) = &lib.downloads else {
            continue;
        };

        if let Some(artifact) = &downloads.artifact {
            let rel = artifact
                .path
                .clone()
                .unwrap_or_else(|| "extra.jar".to_string());
            let target = libs_dir.join(rel);

            download_file(
                &client,
                &artifact.url,
                &target,
                DownloadPhase::Libraries,
                cancel,
                event_cb,
            )?;

            if seen_paths.insert(target.clone()) {
                classpath.push(target.to_string_lossy().to_string());
            }
        }

        if let Some(classifiers) = &downloads.classifiers {
            for (key, artifact) in classifiers {
                if classifier_matches_current_os(key) {
                    let rel = artifact
                        .path
                        .clone()
                        .unwrap_or_else(|| format!("native-{key}.jar"));
                    let target = libs_dir.join(rel);

                    download_file(
                        &client,
                        &artifact.url,
                        &target,
                        DownloadPhase::Natives,
                        cancel,
                        event_cb,
                    )?;

                    if !cancel.load(Ordering::Relaxed) {
                        let _ = extract_natives(&target, &natives_dir);
                    }
                }
            }
        }

        if cancel.load(Ordering::Relaxed) {
            event_cb(LauncherEvent::Cancelled);
            return Err("cancelled".to_string());
        }
    }

    classpath.push(client_jar.to_string_lossy().to_string());
    let cp_joined = classpath.join(classpath_separator());

    let asset_index_id = ver
        .asset_index
        .as_ref()
        .map(|a| a.id.as_str())
        .unwrap_or("legacy")
        .to_string();

    let resolved_game_args = resolve_game_args(
        &ver,
        &profile_cfg,
        &uuid,
        &game_dir,
        &assets_dir,
        &asset_index_id,
    );

    let ram_mb = profile_cfg.ram_mb.unwrap_or(launcher_cfg.default_ram_mb);
    let java_bin = if launcher_cfg.java_bin.trim().is_empty() {
        default_java_bin()
    } else {
        launcher_cfg.java_bin
    };

    event_cb(LauncherEvent::StepChanged {
        step: 4,
        total: 4,
        title: "Start Javy",
    });

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!(
            "[4/4] Start Javy ({java_bin}, {ram_mb}M) dla {} ({uuid})...",
            profile_cfg.username
        ),
    });

    let mut cmd = Command::new(&java_bin);
    cmd.current_dir(&game_dir)
        .arg(format!("-Xmx{ram_mb}M"))
        .arg(format!("-Djava.library.path={}", natives_dir.display()))
        .args(&profile_cfg.extra_jvm_args)
        .arg("-cp")
        .arg(&cp_joined)
        .arg(&ver.main_class)
        .args(resolved_game_args)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    let status = cmd
        .status()
        .map_err(|e| format!("Nie udało się odpalić {java_bin}: {e}"))?;

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!("Gra zakończyła działanie z kodem: {status}"),
    });

    Ok(())
}
