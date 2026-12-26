// app preferences. live-mutable, app-written (via the bridge).
//
// separate from settings.toml on purpose: settings.toml is hacker knobs (paths, remote urls)
// that the user edits and the app reads once at startup. app.toml is the app's own scratch
// for zoom/tabs/layout/behaviour prefs; app writes, qml reads live through the bridge, no restart needed.

use crate::config_root;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct AppSettings {
    pub language: String,
    pub library: LibrarySettings,
    pub display: DisplaySettings,
    #[serde(skip)]
    pub theme: ThemeSettings,
    #[serde(default, rename = "theme", skip_serializing)]
    legacy_theme: Option<ThemeSettings>,
    pub nav: NavSettings,
    pub tabs: TabsSettings,
    #[serde(default)]
    pub showcase: ShowcaseSettings,
    #[serde(default)]
    pub console_mode: ConsoleModeSettings,
    #[serde(default = "default_categories")]
    pub categories: Vec<CategoryEntry>,
    #[serde(default)]
    pub dialog_sizes: BTreeMap<String, [f64; 2]>,
    pub behavior: BehaviorSettings,
    #[serde(default)]
    pub download: DownloadSettings,
    #[serde(default)]
    pub env_sets: Vec<KvSet>,
    #[serde(default)]
    pub dll_sets: Vec<KvSet>,
    #[serde(default)]
    pub template_vars: BTreeMap<String, String>,
    #[serde(default)]
    pub state: AppState,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct AppState {
    pub last_seen_changelog: String,
    pub welcome_seen: bool,
    pub rename_notice_seen: bool,
    pub tours_done: Vec<String>,
    pub last_category: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            language: "system".into(),
            library: LibrarySettings::default(),
            display: DisplaySettings::default(),
            theme: ThemeSettings::default(),
            legacy_theme: None,
            nav: NavSettings::default(),
            tabs: TabsSettings::default(),
            showcase: ShowcaseSettings::default(),
            console_mode: ConsoleModeSettings::default(),
            categories: default_categories(),
            dialog_sizes: BTreeMap::new(),
            behavior: BehaviorSettings::default(),
            download: DownloadSettings::default(),
            env_sets: Vec::new(),
            dll_sets: Vec::new(),
            template_vars: BTreeMap::new(),
            state: AppState::default(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct CategoryEntry {
    #[serde(default = "default_true")]
    pub enabled: bool,
    pub name: String,
    #[serde(default)]
    pub icon: String,
    pub kind: String,
    #[serde(default)]
    pub value: String,
    #[serde(default)]
    pub exclude: Vec<String>,
    #[serde(default)]
    pub auto_name: bool,
}

impl CategoryEntry {
    fn stock(name: &str, icon: &str, kind: &str, value: &str) -> Self {
        Self {
            enabled: true,
            name: name.into(),
            icon: icon.into(),
            kind: kind.into(),
            value: value.into(),
            exclude: Vec::new(),
            auto_name: true,
        }
    }
}

fn default_true() -> bool {
    true
}

fn default_categories() -> Vec<CategoryEntry> {
    vec![
        CategoryEntry::stock("All Games", "sports_esports", "all", ""),
        CategoryEntry::stock("Favourites", "star", "favourite", ""),
        CategoryEntry::stock("Recent", "schedule", "recent", ""),
        CategoryEntry::stock("Wine", "wine", "runner", "wine"),
        CategoryEntry::stock("Native", "terminal", "runner", "native"),
    ]
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KvPair {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct KvSet {
    #[serde(default)]
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub vars: Vec<KvPair>,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct LibrarySettings {
    // effective range 0.6..1.5, qml slider clamps
    pub card_zoom: f64,
    pub card_spacing: i32,
    pub card_elevation: bool,
    // unload store tabs 15s after navigating away, freeing card delegates and decoded banner. even tho this seems useless. the memory usage is the same even after unloading. dunno why. fuck you qml
    pub unload_store_pages: bool,
}

impl Default for LibrarySettings {
    fn default() -> Self {
        Self {
            card_zoom: 1.0,
            card_spacing: 16,
            card_elevation: true,
            unload_store_pages: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct TabsSettings {
    pub show_gachas: bool,
    pub show_epic: bool,
    pub show_gog: bool,
    pub show_nile: bool,
    pub show_steam: bool,
}

impl Default for TabsSettings {
    fn default() -> Self {
        Self {
            show_gachas: true,
            show_epic: true,
            show_gog: true,
            show_nile: true,
            show_steam: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct NavSettings {
    pub width: i32,
    pub collapsed: bool,
}

impl Default for NavSettings {
    fn default() -> Self {
        Self {
            width: 180,
            collapsed: false,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct BehaviorSettings {
    pub minimize_on_launch: bool,
    pub save_game_logs: bool,
    pub logs_kept: i32,
    pub snapshots_kept: i32,
    pub sync_playtime: bool,
    pub auto_check_epic_updates_on_launch: bool,
    pub auto_check_gog_updates_on_launch: bool,
    pub auto_check_updates_on_boot: bool,
    pub auto_queue_predownloads_on_boot: bool,
    pub show_tray_icon: bool,
    pub remember_category: bool,
    pub double_click_launches: bool,
    pub discord_show_launcher: bool,
    pub notify_on_download_complete: bool,
    pub ignore_steam_runners: bool,
    pub desktop_shortcut_on_add: bool,
    pub menu_shortcut_on_add: bool,
    pub steam_shortcut_on_add: bool,
}

impl BehaviorSettings {
    pub fn kept_snapshots(&self) -> usize {
        self.snapshots_kept.clamp(1, 20) as usize
    }
}

impl Default for BehaviorSettings {
    fn default() -> Self {
        Self {
            minimize_on_launch: false,
            save_game_logs: true,
            logs_kept: 3,
            snapshots_kept: 10,
            sync_playtime: true,
            auto_check_epic_updates_on_launch: true,
            auto_check_gog_updates_on_launch: true,
            auto_check_updates_on_boot: false,
            auto_queue_predownloads_on_boot: false,
            show_tray_icon: false,
            remember_category: false,
            double_click_launches: false,
            discord_show_launcher: true,
            notify_on_download_complete: true,
            ignore_steam_runners: false,
            desktop_shortcut_on_add: false,
            menu_shortcut_on_add: false,
            steam_shortcut_on_add: false,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct DownloadSettings {
    // must stay above the sub-tables, toml puts bare keys before them
    pub bandwidth_mb_per_sec: f64,
    pub epic: EpicDownloadSettings,
    pub gog: GogDownloadSettings,
    pub gacha: GachaDownloadSettings,
}
#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct EpicDownloadSettings {
    pub workers: i32,
    pub shared_memory_mb: i32,
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct GogDownloadSettings {
    pub workers: i32,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct GachaDownloadSettings {
    pub max_connections: i32,
    pub patch_threads: i32,
}

impl Default for GachaDownloadSettings {
    fn default() -> Self {
        Self {
            max_connections: 32,
            patch_threads: 4,
        }
    }
}

#[derive(Debug, Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct LogRule {
    pub pattern: String,
    pub color: String,
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct DisplaySettings {
    pub shell: String,
    // browser-style ui zoom applied via a root Scale transform in Main.qml so every
    // padding/icon/font scales uniformly. bridge clamps this; Ctrl+/- steps by 0.1.
    // this sucks not gonna lie the scaling is so ass it blurs everything
    pub scale: f64,
    pub muted_icons: bool,
    pub dimmed_text_opacity: f64,
    pub filled_icons: bool,
    pub reduced_motion: bool,
    pub progress_style: String,
    pub show_hidden: bool,
    pub dim_hidden: bool,
    pub show_steam_prefixes: bool,
    pub card_flow: String,
    pub card_sort: String,
    pub card_style: String,
    pub card_play_button: bool,
    pub floating_bar_style: String,
    pub floating_bar_height: i32,
    pub floating_bar_opaque: bool,
    pub highlight_logs: bool,
    pub muted_logs: bool,
    pub inline_literals: bool,
    pub log_rules: Vec<LogRule>,
}

impl Default for DisplaySettings {
    fn default() -> Self {
        Self {
            shell: "desktop".into(),
            scale: 1.0,
            muted_icons: false,
            dimmed_text_opacity: 0.55,
            filled_icons: false,
            reduced_motion: false,
            progress_style: "rope".into(),
            show_hidden: false,
            dim_hidden: false,
            show_steam_prefixes: false,
            card_flow: "left".into(),
            card_sort: "default".into(),
            card_style: "vignette".into(),
            card_play_button: false,
            floating_bar_style: "floating".into(),
            floating_bar_height: 56,
            floating_bar_opaque: false,
            highlight_logs: true,
            muted_logs: false,
            inline_literals: true,
            log_rules: Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ThemeSettings {
    pub follow_system_colors: bool,
    pub follow_system_font: bool,
    pub font_family: String,
    pub font_family_mono: String,
    pub font_family_logs: String,
    pub colors: BTreeMap<String, String>,
    pub fonts: BTreeMap<String, u32>,
    pub radii: BTreeMap<String, u32>,
}

impl Default for ThemeSettings {
    fn default() -> Self {
        Self {
            follow_system_colors: true,
            follow_system_font: true,
            font_family: String::new(),
            font_family_mono: String::new(),
            font_family_logs: String::new(),
            colors: BTreeMap::new(),
            fonts: BTreeMap::new(),
            radii: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ShowcaseSettings {
    pub zoom: f64,
    pub layout: String,
    pub alignment: String,
    pub news: bool,
    pub news_zoom: f64,
    pub frosted_panels: bool,
    pub frost_strength: f64,
    pub frost_quality: String,
    pub add_on_top: bool,
    pub window_buttons: bool,
}

impl Default for ShowcaseSettings {
    fn default() -> Self {
        Self {
            zoom: 0.0,
            layout: "floating".into(),
            alignment: "center".into(),
            news: true,
            news_zoom: 1.0,
            frosted_panels: true,
            frost_strength: 1.0,
            frost_quality: "medium".into(),
            add_on_top: false,
            window_buttons: true,
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize)]
#[serde(default)]
pub struct ConsoleModeSettings {
    pub background: String,
    pub shader_backgrounds: bool,
    #[serde(rename = "active", skip_serializing)]
    legacy_active: bool,
    pub zoom: f64,
}

impl Default for ConsoleModeSettings {
    fn default() -> Self {
        Self {
            background: "wave".into(),
            shader_backgrounds: true,
            legacy_active: false,
            zoom: 1.0,
        }
    }
}

const FILE: &str = "app.toml";
const THEME_FILE: &str = "theme.toml";

pub fn app_settings_path() -> PathBuf {
    config_root::file(FILE)
}

pub fn theme_settings_path() -> PathBuf {
    config_root::file(THEME_FILE)
}

impl ThemeSettings {
    fn read() -> Option<Self> {
        let path = theme_settings_path();
        if !path.exists() {
            return None;
        }
        let body = fs_err::read_to_string(&path)
            .inspect_err(|e| tracing::warn!("{e} - using the default theme"))
            .ok()?;
        toml::from_str(&body)
            .inspect_err(|e| {
                tracing::warn!(
                    "couldn't parse {}: {e} - using the default theme",
                    path.display()
                )
            })
            .ok()
    }

    fn save(&self) -> std::io::Result<()> {
        let body = toml::to_string_pretty(self).map_err(std::io::Error::other)?;
        if fs_err::read_to_string(theme_settings_path()).is_ok_and(|on_disk| on_disk == body) {
            return Ok(());
        }
        config_root::write(THEME_FILE, body)
    }
}

impl AppSettings {
    pub fn load() -> Self {
        let (mut settings, needs_save) = Self::read_file();
        let legacy_theme = settings.legacy_theme.take();
        let theme_moved = legacy_theme.is_some();
        settings.theme = ThemeSettings::read().or(legacy_theme).unwrap_or_default();
        let zoom_inherited = settings.inherit_showcase_zoom();
        if (needs_save || theme_moved || zoom_inherited)
            && let Err(e) = settings.save()
        {
            tracing::warn!("couldn't save settings: {e} - running in-memory only");
        }
        settings
    }

    fn read_file() -> (Self, bool) {
        let path = app_settings_path();
        if !path.exists() {
            return (Self::default(), true);
        }
        match fs_err::read_to_string(&path) {
            Ok(body) => match toml::from_str::<AppSettings>(&body) {
                Ok(mut settings) => {
                    let shell_moved = settings.migrate_console_active();
                    (settings, shell_moved)
                }
                Err(e) => {
                    tracing::warn!("couldn't parse {}: {} - using defaults", path.display(), e);
                    (Self::default(), false)
                }
            },
            Err(e) => {
                tracing::warn!("{e} - using defaults");
                (Self::default(), false)
            }
        }
    }

    fn migrate_console_active(&mut self) -> bool {
        let active = std::mem::take(&mut self.console_mode.legacy_active);
        if active {
            self.display.shell = "console".into();
        }
        active
    }

    fn inherit_showcase_zoom(&mut self) -> bool {
        let unset = self.showcase.zoom <= 0.0;
        if unset {
            self.showcase.zoom = self.display.scale;
        }
        unset
    }

    pub fn set_shell(shell: &str) {
        let mut settings = Self::load();
        settings.display.shell = shell.into();
        let _ = settings.save();
    }

    // atomic write (tmp + rename) so a crash mid-save cant leave a half-written file (hopefully)
    pub fn save(&self) -> std::io::Result<()> {
        self.theme.save()?;
        let body = toml::to_string_pretty(self)
            .map(|s| {
                s.replace(
                    "\n[state]\n",
                    "\n# this section is omikuji's own bookkeeping for how it should behave, not meant to be edited by hand\n[state]\n",
                )
            })
            .map_err(std::io::Error::other)?;
        config_root::write(FILE, body)
    }
}
