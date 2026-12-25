use crate::mojang::{ProfileConfig, VersionJson};

pub(crate) fn offline_uuid(username: &str) -> String {
    let mut digest = md5::compute(format!("OfflinePlayer:{username}").as_bytes()).0;
    digest[6] = (digest[6] & 0x0f) | 0x30;
    digest[8] = (digest[8] & 0x3f) | 0x80;
    let hex: String = digest.iter().map(|b| format!("{b:02x}")).collect();
    format!(
        "{}-{}-{}-{}-{}",
        &hex[0..8],
        &hex[8..12],
        &hex[12..16],
        &hex[16..20],
        &hex[20..32]
    )
}

pub(crate) fn resolve_game_args(
    ver: &VersionJson,
    profile_cfg: &ProfileConfig,
    uuid: &str,
    game_dir: &std::path::Path,
    assets_dir: &std::path::Path,
    asset_index_id: &str,
) -> Vec<String> {
    // game args: modern -> arguments.game, legacy -> minecraftArguments
    let mut game_args: Vec<String> = Vec::new();
    if let Some(args) = &ver.arguments {
        for item in &args.game {
            if let Some(s) = item.as_str() {
                game_args.push(s.to_string());
            }
        }
    } else if let Some(legacy_args) = &ver.minecraft_arguments {
        game_args = legacy_args.split_whitespace().map(str::to_string).collect();
    }

    let replacements = [
        ("${auth_player_name}", profile_cfg.username.as_str()),
        ("${version_name}", profile_cfg.version.as_str()),
        ("${game_directory}", game_dir.to_str().unwrap_or(".")),
        ("${assets_root}", assets_dir.to_str().unwrap_or(".")),
        ("${assets_index_name}", asset_index_id),
        ("${auth_uuid}", uuid),
        ("${auth_access_token}", "0"),
        ("${user_type}", "legacy"),
        ("${version_type}", "release"),
    ];

    game_args
        .into_iter()
        .map(|mut arg| {
            for (k, v) in replacements {
                arg = arg.replace(k, v);
            }
            arg
        })
        .collect()
}
