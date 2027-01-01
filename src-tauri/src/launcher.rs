use crate::config::ensure_config_with_overrides;
use crate::download::download_file;
use crate::assets::ensure_assets_for_version;
use crate::events::{DownloadPhase, LauncherEvent, LogLevel};

use crate::game_args::resolve_game_args;
use crate::microsoft_auth::{get_minecraft_auth, MinecraftAuthData};
use crate::mojang::MANIFEST_URL;
use crate::mojang::{Manifest, VersionJson};
use crate::natives::extract_natives;
use crate::os::{
    classifier_matches_current_os, classpath_separator, current_os_name, default_java_bin,
    library_allowed_on_current_os,
};

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::AtomicBool;
use std::sync::atomic::Ordering;
use std::sync::Mutex;

static GAME_CHILD_PID: Mutex<Option<u32>> = Mutex::new(None);
static GAME_PROFILE_ID: Mutex<Option<String>> = Mutex::new(None);

pub(crate) fn set_game_profile_id(id: Option<String>) {
    let mut guard = GAME_PROFILE_ID
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    *guard = id;
}

pub(crate) fn get_game_profile_id() -> Option<String> {
    GAME_PROFILE_ID
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub(crate) fn clear_game_state() {
    {
        let mut pid_guard = GAME_CHILD_PID
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *pid_guard = None;
    }

    {
        let mut profile_guard = GAME_PROFILE_ID
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *profile_guard = None;
    }
}

pub(crate) fn run(
    offline: bool,
    root_abs: PathBuf,
    profile_id: String,
    version: String,
    nick: String,
) -> Result<(), String> {
    let cancel = AtomicBool::new(false);
    run_with_events(
        &cancel,
        offline,
        root_abs,
        profile_id,
        version,
        nick,
        &|ev| match ev {
            // launcher prints to stdout for now
            // (event plumbing to UI can be added later)
            LauncherEvent::Log { message, .. } => println!("{message}"),
            LauncherEvent::StepChanged { step, total, title } => {
                println!("[{step}/{total}] {title}...");
            }
            _ => {}
        },
    )
}

/// Pobiera JAR Forge loadera i zwraca ścieżkę do pliku oraz ewentualny plik instalacyjny.
#[allow(dead_code)]
fn download_forge_loader(
    client: &reqwest::blocking::Client,
    mc_version: &str,
    loader_dir: &Path,
    cancel: &AtomicBool,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(PathBuf, Option<PathBuf>), String> {
    // Forge używa innego API niż Fabric - pobieramy z Forge installer
    // Format: https://maven.minecraftforge.net/net/minecraftforge/forge/{version}/forge-{version}-installer.jar
    let meta_url = format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{mc_version}/maven-metadata.xml");

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: "Pobieranie metadanych Forge...".to_string(),
    });

    let meta_response = client
        .get(&meta_url)
        .send()
        .map_err(|e| format!("Błąd pobierania metadanych Forge: {e}"))?;

    if !meta_response.status().is_success() {
        // Alternatywna metoda: używanie stałej wersji dla popularnych wersji MC
        // Spróbujemy pobrać najnowszą dostępną wersję forge dla tej wersji MC
        event_cb(LauncherEvent::Log {
            level: LogLevel::Warn,
            message: format!("Nie udało się pobrać metadanych Forge, próbuję bezpośrednio dla {}...", mc_version),
        });
    }

    // Podejście alternatywne: używamy API Forge
    let _forge_api_url = format!("https://files.minecraftforge.net/maven/net/minecraftforge/forge/{mc_version}/forge-{mc_version}-miner.json");

    // Spróbuj pobierania przez Forge API lub fallback do popularnych wersji
    let (forge_version, installer_url) = {
        // Lista popularnych par MC:Forge (można rozszerzyć)
        let known_versions = [
            ("1.20.1", "47.4.0", "https://maven.minecraftforge.net/net/minecraftforge/forge/47.4.0-1.20.1-forge/47.4.0-1.20.1-forge-installer.jar"),
            ("1.19.4", "45.5.0", "https://maven.minecraftforge.net/net/minecraftforge/forge/45.5.0-1.19.4-forge/45.5.0-1.19.4-forge-installer.jar"),
            ("1.18.2", "40.2.20", "https://maven.minecraftforge.net/net/minecraftforge/forge/40.2.20-1.18.2-forge/40.2.20-1.18.2-forge-installer.jar"),
            ("1.16.5", "36.2.42", "https://maven.minecraftforge.net/net/minecraftforge/forge/36.2.42-1.16.5-forge/36.2.42-1.16.5-forge-installer.jar"),
            ("1.12.2", "28.2.25", "https://maven.minecraftforge.net/net/minecraftforge/forge/28.2.25-1.12.2-forge/28.2.25-1.12.2-forge-installer.jar"),
        ];

        let mut forge_ver: &str = "autodetect";
        let mut installer_url =
            format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{mc_version}-installer/{mc_version}-installer.jar");

        for (mc_ver, ver, url) in known_versions.iter() {
            if mc_version == *mc_ver {
                forge_ver = ver;
                installer_url = url.to_string();
                break;
            }
        }

        (forge_ver.to_string(), installer_url)
    };

    let _installer_jar = if forge_version == "autodetect" {
        let parts: Vec<&str> = mc_version.split('.').collect();
        if parts.len() >= 3 {
            let major = parts[0].trim_start_matches('1');
            let minor = parts[1];
            // Prosta dedukcja wersji na podstawie MC version
            let forge_ver = match (major, minor) {
                ("1", "21") => "48.0.0",
                ("1", "20") => "47.4.0",
                ("1", "19") => "45.5.0",
                ("1", "18") => "40.2.20",
                ("1", "17") => "37.1.0",
                ("1", "16") => "36.2.0",
                ("1", "15") => "31.0.0",
                ("1", "14") => "28.0.0",
                _ => "47.4.0",
            };
            format!("{}-{}forge", mc_version, forge_ver)
        } else {
            mc_version.to_string()
        }
    } else {
        forge_version.clone()
    };

    // Dla wersji 1.20.1+ używamy Forge MDK/installer
    let installer_path = loader_dir.join(format!("forge-{}-installer.jar", forge_version));

    if !installer_path.exists() {
        // Użyj znanej wersji jeśli dostępna
        let download_url = if installer_url.starts_with("http") && !installer_url.contains("autodetect") {
            installer_url
        } else {
            format!("https://maven.minecraftforge.net/net/minecraftforge/forge/{}-installer/{}", forge_version, installer_url)
        };

        event_cb(LauncherEvent::Log {
            level: LogLevel::Info,
            message: format!("Pobieranie Forge loadera {}...", forge_version),
        });

        download_file(
            client,
            &download_url,
            &installer_path,
            DownloadPhase::Libraries,
            cancel,
            event_cb,
        )?;
    }

    // Dla prostoty zwracamy główną klasę Forge
    // W rzeczywistości Forge wymaga więcej logiki przy instalacji
    let modjar = loader_dir.join(format!("forge-{}.jar", forge_version));

    Ok((installer_path, Some(modjar)))
}

/// Pobiera JAR Fabric loadera z Meta Fabric API i zwraca ścieżkę do pliku.
fn download_fabric_loader(
    client: &reqwest::blocking::Client,
    mc_version: &str,
    loader_dir: &Path,
    cancel: &AtomicBool,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(PathBuf, Vec<PathBuf>), String> {
    // Note: for some MC versions the `/latest` endpoint may fail (e.g. "no loader version found for latest").
    // Use the full list and pick the stable loader.
    let meta_url = format!("https://meta.fabricmc.net/v2/versions/loader/{mc_version}");
    let resp = client
        .get(&meta_url)
        .send()
        .map_err(|e| format!("Błąd pobierania metadanych Fabric: {e}"))?;

    let status = resp.status();
    let body_bytes = resp
        .bytes()
        .map_err(|e| format!("Błąd odczytu metadanych Fabric (HTTP {status}): {e}"))?;

    let preview_len = body_bytes.len().min(500);
    let body_preview = String::from_utf8_lossy(&body_bytes[..preview_len]);

    if !status.is_success() {
        return Err(format!(
            "Błąd pobierania metadanych Fabric (HTTP {status}) dla MC wersji {mc_version}. Body preview: {body_preview}"
        ));
    }

    let loader_meta: serde_json::Value = serde_json::from_slice(&body_bytes)
        .map_err(|e| format!("Błąd parsowania metadanych Fabric: {e}. Body preview: {body_preview}"))?;

    let chosen = match &loader_meta {
        serde_json::Value::Array(items) => {
            items
                .iter()
                .find(|it| it["loader"]["stable"].as_bool() == Some(true))
                .or_else(|| items.first())
                .ok_or_else(|| "Brak danych loadera Fabric".to_string())?
        }
        _ => &loader_meta,
    };

    let loader_version = chosen["loader"]["version"]
        .as_str()
        .ok_or_else(|| "Nie znaleziono wersji Fabric loadera".to_string())?;
    let maven_artifact = chosen["loader"]["maven"]
        .as_str()
        .or_else(|| chosen["loader"]["maven"]["artifact"].as_str())
        .ok_or_else(|| "Nie znaleziono artefaktu Maven Fabric".to_string())?;
    // maven.artifact is in the form: "net.fabricmc:fabric-loader:0.20.1"
    // Convert it into the canonical maven URL: groupId path / artifact / version / artifact-version.jar
    // (Example: net.fabricmc:fabric-loader:0.20.1 -> net/fabricmc/fabric-loader/0.20.1/fabric-loader-0.20.1.jar)
    let jar_url = {
        let mut parts = maven_artifact.split(':');
        let group = parts
            .next()
            .ok_or_else(|| "Niepoprawne maven.artifact (brak group)".to_string())?;
        let artifact = parts
            .next()
            .ok_or_else(|| "Niepoprawne maven.artifact (brak artifact)".to_string())?;
        let version = parts
            .next()
            .ok_or_else(|| "Niepoprawne maven.artifact (brak version)".to_string())?;

        let group_path = group.replace('.', "/");
        format!(
            "https://maven.fabricmc.net/{group_path}/{artifact}/{version}/{artifact}-{version}.jar"
        )
    };


    let jar_path = loader_dir.join(format!("fabric-loader-{loader_version}.jar"));

    if !jar_path.exists() {
        event_cb(LauncherEvent::Log {
            level: LogLevel::Info,
            message: format!("Pobieranie Fabric loadera {loader_version}..."),
        });
        download_file(
            client,
            &jar_url,
            &jar_path,
            DownloadPhase::Libraries,
            cancel,
            event_cb,
        )?;
    }

    // Fabric loader "knot" expects certain ASM/libs on the classpath.
    // These are provided by launcherMeta libraries; when missing, KnotClient fails early.
    let launcher_libs_dir = loader_dir.join("launcher-libs");
    fs::create_dir_all(&launcher_libs_dir).map_err(|e| e.to_string())?;

    let mut launcher_lib_paths: Vec<PathBuf> = Vec::new();
    let mut seen: HashSet<PathBuf> = HashSet::new();

    let mut handle_libs = |libs: &serde_json::Value| -> Result<(), String> {
        let Some(arr) = libs.as_array() else {
            return Ok(());
        };

        for lib in arr {
            let name = lib["name"]
                .as_str()
                .ok_or_else(|| "Fabric launcherMeta library missing name".to_string())?;
            let base_url = lib["url"].as_str().unwrap_or("https://maven.fabricmc.net/");

            let parts: Vec<&str> = name.split(':').collect();
            if parts.len() != 3 {
                return Err(format!(
                    "Unexpected maven coord format for Fabric launcherMeta lib: {name}"
                ));
            }

            let group = parts[0];
            let artifact = parts[1];
            let version = parts[2];

            let group_path = group.replace('.', "/");
            let file_name = format!("{artifact}-{version}.jar");

            let jar_url = format!(
                "{base_url}/{group_path}/{artifact}/{version}/{file_name}",
                base_url = base_url.trim_end_matches('/')
            );

            let rel_path = Path::new(&group_path)
                .join(artifact)
                .join(version)
                .join(&file_name);
            let target = launcher_libs_dir.join(rel_path);

            if seen.insert(target.clone()) {
                download_file(
                    client,
                    &jar_url,
                    &target,
                    DownloadPhase::Libraries,
                    cancel,
                    event_cb,
                )?;
                launcher_lib_paths.push(target);
            }
        }

        Ok(())
    };

    handle_libs(&chosen["launcherMeta"]["libraries"]["common"])?;
    handle_libs(&chosen["launcherMeta"]["libraries"]["client"])?;

    Ok((jar_path, launcher_lib_paths))
}


pub(crate) fn run_with_events(
    cancel: &AtomicBool,
    offline: bool,
    root_abs: PathBuf,
    profile_id: String,
    version: String,
    nick: String,
    event_cb: &impl Fn(LauncherEvent),
) -> Result<(), String> {
    // Always clear running state on normal completion or panic unwind.
    // This prevents a "stuck running" UI state after unexpected release-only failures.
    struct GameStateReset;
    impl Drop for GameStateReset {
        fn drop(&mut self) {
            // Must not panic: if a thread panicked, we still need UI state to recover.
            clear_game_state();
        }
    }

    let _reset_state = GameStateReset;

    fs::create_dir_all(&root_abs).map_err(|e| e.to_string())?;

    let profile_id_clone = profile_id.clone();
    let (launcher_cfg, profile_cfg, _profile_id) = ensure_config_with_overrides(
        &root_abs,
        Some(profile_id_clone),
        Some(version),
        Some(nick),
    )?;

    let profile_id = _profile_id;

    let offline = offline;

    // Keep UI-provided loader behavior: launcher is still Fabric-only in this codebase.
    let _ = offline;

    if profile_cfg.loader != "fabric" {
        event_cb(LauncherEvent::Log {
            level: LogLevel::Warn,
            message: format!(
                "Loader in profile.json is '{}' but this launcher is Fabric-only; running as Fabric.",
                profile_cfg.loader
            ),
        });
    }

    let auth = if offline {
        event_cb(LauncherEvent::Log {
            level: LogLevel::Info,
            message: "Tryb offline — pomijam logowanie Microsoft.".to_string(),
        });
        MinecraftAuthData::offline(&profile_cfg.username)
    } else {
        get_minecraft_auth(&root_abs, cancel, event_cb)?
    };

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
            auth.username,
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

    // Ensure Minecraft assets (indexes/objects) are present + verified before launching Java.
    // This is required for voice/sounds and in-game subtitles/text to work reliably,
    // especially on fresh installs and when running from AppImage.
    ensure_assets_for_version(&client, cancel, offline, &assets_dir, &ver, event_cb)?;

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

    // Fabric-only bootstrap: always download Fabric loader and override main class.
    let main_class = "net.fabricmc.loader.impl.launch.knot.KnotClient".to_string();

    let loader_dir = root_abs.join("shared").join("loaders").join("fabric");
    fs::create_dir_all(&loader_dir).map_err(|e| e.to_string())?;

    let (fabric_jar, launcher_libs) = download_fabric_loader(
        &client,
        &profile_cfg.version,
        &loader_dir,
        cancel,
        event_cb,
    )?;
    classpath.push(fabric_jar.to_string_lossy().to_string());
    for p in &launcher_libs {
        classpath.push(p.to_string_lossy().to_string());
    }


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

    let mut resolved_game_args = resolve_game_args(
        &ver,
        &profile_cfg,
        &auth,
        &game_dir,
        &assets_dir,
        &asset_index_id,
    );
    // No additional game args from UI for now.

    // Memory sliders in UI are treated as global JVM defaults.
    // We therefore use launcher.json values (not per-profile overrides).
    let ram_mb = launcher_cfg.default_ram_mb;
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
            "[4/4] Start Javy ({java_bin}, Xms{}M, Xmx{ram_mb}M) dla {} ({})...",
            launcher_cfg.default_xms_mb,
            auth.username,
            auth.uuid
        ),
    });

    let mut cmd = Command::new(&java_bin);
    // Run the game from the instance directory so Minecraft/mods write logs/config
    // into the writable profile/game folder (not the AppImage mount).
    cmd.current_dir(&game_dir)
        .arg(format!("-Xms{}M", launcher_cfg.default_xms_mb))
        .arg(format!("-Xmx{ram_mb}M"))
        .arg(format!("-Djava.library.path={}", natives_dir.display()))
        .args(&profile_cfg.extra_jvm_args)
        .arg("-cp")
        .arg(&cp_joined)
        .arg(&main_class)
        .args(resolved_game_args)
        .stdout(Stdio::inherit())
        .stderr(Stdio::inherit());

    let mut child = cmd
        .spawn()
        .map_err(|e| {
            log::error!("[nyxel-launcher] failed to spawn game: {e}");
            format!("Nie udało się odpalić {java_bin}: {e}")
        })?;

    let pid = child.id();

    {
        let mut guard = GAME_CHILD_PID
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        *guard = Some(pid);
    }

    set_game_profile_id(Some(profile_id.clone()));

    event_cb(LauncherEvent::Log {
        level: LogLevel::Info,
        message: format!("Gra uruchomiona dla profilu {profile_id} (pid {pid})"),
    });

    // Wait for the game process to exit.
    // `clear_game_state()` is handled by `_reset_state` even if unwinding happens.
    let status_res = child.wait().map_err(|e| e.to_string());

    // Clear explicitly too (normal completion path).
    clear_game_state();

    match status_res {
        Ok(status) => {
            event_cb(LauncherEvent::Log {
                level: LogLevel::Info,
                message: format!("Gra zakończyła działanie z kodem: {status}"),
            });
            Ok(())
        }
        Err(e) => {
            event_cb(LauncherEvent::Log {
                level: LogLevel::Error,
                message: format!("Gra zakończyła się błędem: {e}"),
            });
            Err(e)
        }
    }
}

pub(crate) fn kill_game() -> Result<(), String> {
    let pid_opt = {
        let mut guard = GAME_CHILD_PID
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        guard.take()
    };

    if let Some(pid) = pid_opt {
        let status = if cfg!(target_os = "windows") {
            Command::new("taskkill")
                .args(["/PID", &pid.to_string(), "/F"])
                .status()
                .map_err(|e| format!("Nie udało się zabić procesu gry: {e}"))?
        } else {
            Command::new("kill")
                .arg(pid.to_string())
                .status()
                .map_err(|e| format!("Nie udało się zabić procesu gry: {e}"))?
        };

        // Regardless of kill() exit status, clear UI-visible state.
        clear_game_state();

        if status.success() {
            println!("[nyxel-launcher] Zabito proces gry (pid {pid}).");
            Ok(())
        } else {
            Err(format!("Proces gry (pid {pid}) nie został zabity"))
        }
    } else {
        // Inconsistent state: UI may think a game is running, but we have no PID.
        // Clear UI-visible state so the user can launch again.
        clear_game_state();
        Err("Brak uruchomionego procesu gry (brak PID) — wyczyszczono stan UI".to_string())
    }
}

