use serde::{Deserialize, Serialize};

pub const MANIFEST_URL: &str = "https://piston-meta.mojang.com/mc/game/version_manifest_v2.json";

#[derive(Serialize, Deserialize)]
pub(crate) struct LauncherConfig {
    pub(crate) active_profile: String,
    pub(crate) default_ram_mb: u32,

    #[serde(default = "default_xms_mb")]
    pub(crate) default_xms_mb: u32,

    pub(crate) java_bin: String,
}

fn default_xms_mb() -> u32 {
    2048
}

#[derive(Serialize, Deserialize)]
pub(crate) struct ProfileConfig {
    pub(crate) name: String,
    pub(crate) version: String,
    pub(crate) username: String,
    pub(crate) ram_mb: Option<u32>,
    #[serde(default)]
    pub(crate) extra_jvm_args: Vec<String>,
    #[serde(default = "default_loader")]
    pub(crate) loader: String,
    pub(crate) loader_main_class: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct Manifest {
    pub versions: Vec<ManifestVersion>,
}

#[derive(Deserialize)]
pub(crate) struct ManifestVersion {
    pub id: String,
    pub url: String,
}

#[derive(Deserialize)]
pub(crate) struct VersionJson {
    pub downloads: VersionDownloads,
    pub libraries: Vec<Library>,
    #[serde(rename = "assetIndex")]
    pub asset_index: Option<AssetIndex>,
    #[serde(rename = "minecraftArguments")]
    pub minecraft_arguments: Option<String>,
    pub arguments: Option<Arguments>,
}

#[derive(Deserialize)]
pub(crate) struct VersionDownloads {
    pub client: DownloadArtifact,
}

#[derive(Deserialize)]
pub(crate) struct DownloadArtifact {
    pub url: String,
    pub path: Option<String>,
}

#[derive(Deserialize)]
pub(crate) struct AssetIndex {
    pub id: String,

    // In some Minecraft version.json formats assetIndex includes a direct download URL,
    // in others it only provides sha1/size.
    #[serde(default)]
    pub url: Option<String>,

    #[serde(default)]
    pub sha1: Option<String>,

    #[serde(default)]
    pub size: Option<u64>,
}

#[derive(Deserialize)]
pub(crate) struct Arguments {
    pub game: Vec<serde_json::Value>,
}

#[derive(Deserialize)]
pub(crate) struct Library {
    pub downloads: Option<LibraryDownloads>,
    pub rules: Option<Vec<Rule>>,
}

#[derive(Deserialize)]
pub(crate) struct LibraryDownloads {
    pub artifact: Option<DownloadArtifact>,
    pub classifiers: Option<std::collections::BTreeMap<String, DownloadArtifact>>,
}

#[derive(Deserialize)]
pub(crate) struct Rule {
    pub action: String,
    pub os: Option<OsRule>,
}

#[derive(Deserialize)]
pub(crate) struct OsRule {
    pub name: Option<String>,
    pub arch: Option<String>,
}

fn default_loader() -> String {
    "fabric".to_string()
}
