// launcher settings. loaded once at startup into a OnceLock singleton.
//
// ui preferences (zoom, theme, tab visibility) live in app_settings.rs,
// different lifecycle, different audience. different mind. alpha or beta. your choice mate.

use crate::config_root::{self, SETTINGS_FILE};
use crate::http;
use crate::string_enum::string_enum;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicBool, Ordering};

pub const SCHEMA_VERSION: u32 = 1;

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct Settings {
    pub schema_version: u32,
    pub paths: PathsSettings,
    pub assets: AssetsSettings,
    pub scripts: ScriptsSettings,
    pub components: ComponentsSettings,
    pub steam: SteamSettings,
    pub media: MediaSettings,
    pub github: GithubSettings,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct MediaSettings {
    pub sgdb_api_key: String,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct GithubSettings {
    pub token: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ApiKey {
    SteamGridDb,
    Steam,
    Github,
}

string_enum!(ApiKey {
    SteamGridDb => "sgdb",
    Steam => "steam",
    Github => "github",
});

impl ApiKey {
    fn slot(self, settings: &mut Settings) -> &mut String {
        match self {
            Self::SteamGridDb => &mut settings.media.sgdb_api_key,
            Self::Steam => &mut settings.steam.api_key,
            Self::Github => &mut settings.github.token,
        }
    }

    pub fn saved(self) -> String {
        read_disk()
            .map(|mut s| std::mem::take(self.slot(&mut s)))
            .unwrap_or_default()
    }

    pub fn save(self, value: &str) -> std::io::Result<()> {
        update(|s| *self.slot(s) = value.trim().to_string())
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ScriptsSettings {
    pub fetch_url: String,
}

impl Default for ScriptsSettings {
    fn default() -> Self {
        Self {
            fetch_url: "https://raw.githubusercontent.com/omikuji-launcher/omikuji-scripts/master"
                .into(),
        }
    }
}

// install_dirs is for steam installs the built-ins miss (appimage users smh)
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct SteamSettings {
    pub api_key: String,
    pub install_dirs: Vec<String>,
}

// paths are stored as strings so a leading `~` survives TOML round-trips;
// accessors shellexpand::tilde on read.
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct PathsSettings {
    pub library_dir: String,
    pub gachas_dir: String,
    pub pulls_history_dir: String,
    pub components_dir: String,
    pub runners_dir: String,
    pub layers_dir: String,
    pub tools_dir: String,
    pub prefixes_dir: String,
    pub cache_dir: String,
    pub logs_dir: String,
    pub runtime_dir: String,
    pub scripts_dir: String,
    pub saves_dir: String,
    pub desktop_dir: String,
}

fn path_string(path: PathBuf) -> String {
    path.to_string_lossy().into_owned()
}

impl Default for PathsSettings {
    fn default() -> Self {
        let base = crate::data_dir();
        let s = |sub: &str| path_string(base.join(sub));
        Self {
            library_dir: s("library"),
            gachas_dir: s("gachas"),
            pulls_history_dir: s("gachas/pulls_history"),
            components_dir: s("components"),
            runners_dir: s("components/runners"),
            layers_dir: s("components/layers"),
            tools_dir: s("components/tools"),
            prefixes_dir: s("prefixes"),
            cache_dir: s("cache"),
            logs_dir: s("cache/logs"),
            runtime_dir: s("runtime"),
            scripts_dir: s("scripts"),
            saves_dir: s("saves"),
            desktop_dir: dirs::desktop_dir()
                .map(path_string)
                .unwrap_or_else(|| "~/Desktop".into()),
        }
    }
}

impl PathsSettings {
    pub fn into_xdg(self) -> Self {
        let xdg = |base: Option<PathBuf>, sub: &str| base.map(|base| path_string(base.join(sub)));
        Self {
            cache_dir: xdg(dirs::cache_dir(), "omikuji").unwrap_or(self.cache_dir),
            logs_dir: xdg(dirs::state_dir(), "omikuji/logs").unwrap_or(self.logs_dir),
            ..self
        }
    }
}

// single source of truth for the assets repo; fetcher appends paths like
// `gacha/{pub}/{game}/manifest.json`. repointing to a fork is a one-line edit
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AssetsSettings {
    pub fetch_url: String,
}

const ASSETS_URL: &str = "https://raw.githubusercontent.com/omikuji-launcher/omikuji-assets/dist";
const MAIN_ASSETS_URL: &str =
    "https://raw.githubusercontent.com/omikuji-launcher/omikuji-assets/main";

impl Default for AssetsSettings {
    fn default() -> Self {
        Self {
            fetch_url: ASSETS_URL.into(),
        }
    }
}

impl AssetsSettings {
    pub fn base(&self) -> Option<&str> {
        Some(self.fetch_url.trim()).filter(|base| !base.is_empty())
    }

    pub fn url(&self, path: &str) -> Option<String> {
        self.base().map(|base| http::join_url(base, path))
    }

    fn follow_dist(&mut self) -> bool {
        let moved = self.fetch_url == MAIN_ASSETS_URL;
        if moved {
            self.fetch_url = ASSETS_URL.into();
        }
        moved
    }
}

// clearing a component field breaks that component's install; theres no compile-time fallback
#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ComponentsSettings {
    pub umu_run: String,
    pub hpatchz: String,
    pub legendary: String,
    pub gogdl: String,
    pub nile: String,
    pub egl_dummy: String,
    pub comet: String,
    pub noisette: String,
}

impl Default for ComponentsSettings {
    fn default() -> Self {
        Self {
            umu_run: "https://api.github.com/repos/Open-Wine-Components/umu-launcher/releases/latest".into(),
            hpatchz: "https://api.github.com/repos/sisong/HDiffPatch/releases/latest".into(),
            legendary: "https://api.github.com/repos/legendary-gl/legendary/releases/latest".into(),
            gogdl: "https://api.github.com/repos/Heroic-Games-Launcher/heroic-gogdl/releases/latest".into(), // why does gogdl feels like a gurgle. goGLdl
            nile: "https://api.github.com/repos/imLinguin/nile/releases/latest".into(),
            egl_dummy: "https://raw.githubusercontent.com/omikuji-launcher/omikuji-assets/main/runtime/epic/EpicGamesLauncher.exe".into(),
            comet: "https://api.github.com/repos/imLinguin/comet/releases/latest".into(),
            noisette: "https://api.github.com/repos/reakjra/noisette/releases/latest".into(),
        }
    }
}

static SETTINGS: OnceLock<Settings> = OnceLock::new();
static SEEDED: AtomicBool = AtomicBool::new(false);

pub fn settings_path() -> PathBuf {
    config_root::file(SETTINGS_FILE)
}

pub fn get() -> &'static Settings {
    SETTINGS.get_or_init(load_or_default)
}

pub fn seeded_this_run() -> bool {
    SEEDED.load(Ordering::Relaxed)
}

fn seed(settings: &Settings) {
    if config_root::legacy_pending() {
        return;
    }
    match save(settings) {
        Ok(()) => SEEDED.store(true, Ordering::Relaxed),
        Err(e) => tracing::warn!(
            "couldn't write defaults to {}: {e} - running in-memory only",
            settings_path().display()
        ),
    }
}

pub fn adopt_root() {
    config_root::adopt();
    seed(get());
}

pub fn save_xdg_paths() -> std::io::Result<()> {
    update(|s| s.paths = std::mem::take(&mut s.paths).into_xdg())
}

// the singleton is a startup snapshot so edits go through the file and apply on restart
pub fn update(edit: impl FnOnce(&mut Settings)) -> std::io::Result<()> {
    let mut settings = read_disk()?;
    edit(&mut settings);
    save(&settings)
}

fn read_disk() -> std::io::Result<Settings> {
    let path = settings_path();
    let contents = fs_err::read_to_string(&path)?;
    toml::from_str(&contents)
        .map_err(|e| std::io::Error::other(format!("couldn't parse {}: {e}", path.display())))
}

fn load_or_default() -> Settings {
    if !settings_path().exists() {
        let defaults = Settings::default();
        seed(&defaults);
        return defaults;
    }

    let mut settings = match read_disk() {
        Ok(settings) => settings,
        Err(e) => {
            tracing::warn!("{e} - using defaults");
            return Settings::default();
        }
    };
    if settings.assets.follow_dist()
        && !config_root::legacy_pending()
        && let Err(e) = save(&settings)
    {
        tracing::warn!("couldn't save the new assets url: {e}");
    }
    settings
}

pub fn save(settings: &Settings) -> std::io::Result<()> {
    let body = toml::to_string_pretty(settings).map_err(std::io::Error::other)?;
    let header = "# omikuji settings\n\
                  # edit and restart the launcher to apply.\n\
                  # paths accept `~` (expanded to $HOME on read).\n\n";
    config_root::write(SETTINGS_FILE, format!("{header}{body}"))
}

pub fn expand(path: &str) -> PathBuf {
    PathBuf::from(shellexpand::tilde(path).into_owned())
}
