use crate::microsoft_auth::MinecraftAuthData;
use crate::mojang::{ProfileConfig, VersionJson};

pub(crate) fn resolve_game_args(
    ver: &VersionJson,
    profile_cfg: &ProfileConfig,
    auth: &MinecraftAuthData,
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

    let game_dir_str = game_dir.display().to_string();
    let assets_dir_str = assets_dir.display().to_string();

    let replacements = [
        ("${auth_player_name}", auth.username.as_str()),
        ("${version_name}", profile_cfg.version.as_str()),
        ("${game_directory}", game_dir_str.as_str()),
        ("${assets_root}", assets_dir_str.as_str()),
        ("${assets_index_name}", asset_index_id),
        ("${auth_uuid}", auth.uuid.as_str()),
        ("${auth_access_token}", auth.access_token.as_str()),
        ("${user_type}", auth.user_type),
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
