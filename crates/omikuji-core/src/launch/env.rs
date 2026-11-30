use std::collections::HashMap;
use std::path::Path;

use super::prefix::resolve_prefix;
use super::wine::{PROTONFIXES_DISABLE, ProtonVerb, WineVariant};
use crate::app_settings::{AppSettings, KvSet};
use crate::dll_packs::{DllKind, Layer, resolved_layer};
use crate::library::{Game, SourceKind};
use crate::runners::{self, proton_monkey_patch};
use crate::store::nile;
use crate::store::steam::local as steam_local;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EnvPurpose {
    Session,
    Companion,
    Tool,
}

impl EnvPurpose {
    fn busy_verb(self) -> ProtonVerb {
        match self {
            Self::Companion => ProtonVerb::RunInPrefix,
            _ => ProtonVerb::Run,
        }
    }
}

const BATTLEYE_RUNTIME_APPID: &str = "1161040";
const EAC_RUNTIME_APPID: &str = "1826330";

pub fn build_env(
    game: &Game,
    variant: WineVariant,
    wine_exe: &Path,
    purpose: EnvPurpose,
) -> HashMap<String, String> {
    let mut env = HashMap::new();

    for (k, v) in std::env::vars() {
        env.insert(k, v);
    }

    env.insert("WINEDEBUG".to_string(), String::new());

    let prefix = resolve_prefix(game);
    env.insert(
        "WINEPREFIX".to_string(),
        prefix.to_string_lossy().to_string(),
    );
    env.insert("WINEARCH".to_string(), game.wine.prefix_arch.clone());
    env.insert("WINE".to_string(), wine_exe.to_string_lossy().to_string());

    if variant == WineVariant::Proton {
        let proton_path = if game.wine.version.starts_with("steam:") {
            let steam_version = game
                .wine
                .version
                .strip_prefix("steam:")
                .unwrap_or(&game.wine.version);
            steam_local::resolve_or_default_proton(Some(steam_version)).unwrap_or_default()
        } else {
            runners::installed_runner_dir(&game.wine.version)
                .unwrap_or_else(|| crate::runners_dir().join(&game.wine.version))
        };
        env.insert(
            "PROTONPATH".to_string(),
            proton_path.to_string_lossy().to_string(),
        );
        env.insert(
            "PROTON_VERB".to_string(),
            ProtonVerb::for_prefix(&prefix, purpose.busy_verb())
                .as_str()
                .to_string(),
        );
        if let Some(store) = game.source.kind.umu_store() {
            env.insert("STORE".to_string(), store.to_string());
        }
        env.insert("GAMEID".to_string(), default_game_id(game));
        if purpose != EnvPurpose::Session {
            env.insert(PROTONFIXES_DISABLE.to_string(), "1".to_string());
        }
    }

    env.insert(
        "WINEESYNC".to_string(),
        if game.wine.esync { "1" } else { "0" }.to_string(),
    );
    env.insert(
        "WINEFSYNC".to_string(),
        if game.wine.fsync { "1" } else { "0" }.to_string(),
    );

    if variant == WineVariant::Proton {
        let ntsync = game.wine.ntsync;
        env.insert(
            "PROTON_USE_NTSYNC".to_string(),
            if ntsync { "1" } else { "0" }.to_string(),
        );

        // Proton 11+ uses PROTON_NO_NTSYNC to disable NTSync as seen in cachyos-proton 11.0-20260428
        env.insert(
            "PROTON_NO_NTSYNC".to_string(),
            if ntsync { "0" } else { "1" }.to_string(),
        );
    }

    let layers = DllKind::ALL.map(|k| (k, resolved_layer(game, k)));
    if variant == WineVariant::Proton {
        let dlls_where = |pick: fn(&Layer) -> bool| -> Vec<&str> {
            layers
                .iter()
                .filter(|(_, layer)| pick(layer))
                .map(|(k, _)| k.dlls())
                .collect()
        };
        let pins: Vec<String> = dlls_where(|l| *l == Layer::Off)
            .iter()
            .map(|dlls| format!("{dlls}=b"))
            .collect();
        insert_non_empty(&mut env, proton_monkey_patch::PIN_VAR, pins.join(";"));
        insert_non_empty(
            &mut env,
            proton_monkey_patch::SKIP_VAR,
            dlls_where(|l| matches!(l, Layer::Pack(_))).join(","),
        );
    } else {
        for (k, layer) in &layers {
            let form = if *layer == Layer::Off { "b" } else { "n,b" };
            append_dll_override(&mut env, &format!("{}={form}", k.dlls()));
        }
    }

    if game.wine.dxvk {
        env.insert("WINE_LARGE_ADDRESS_AWARE".to_string(), "1".to_string());
    }

    if game.wine.dxvk_nvapi {
        env.insert("DXVK_ENABLE_NVAPI".to_string(), "1".to_string());
        env.insert("DXVK_NVAPIHACK".to_string(), "0".to_string());
    }

    if variant == WineVariant::Proton {
        if game.wine.battleye
            && let Some(dir) = anticheat_runtime(BATTLEYE_RUNTIME_APPID)
        {
            env.insert("PROTON_BATTLEYE_RUNTIME".to_string(), dir);
        }
        if game.wine.easyanticheat
            && let Some(dir) = anticheat_runtime(EAC_RUNTIME_APPID)
        {
            env.insert("PROTON_EAC_RUNTIME".to_string(), dir);
        }
    }

    if game.wine.fsr {
        env.insert("WINE_FULLSCREEN_FSR".to_string(), "1".to_string());
    }

    if game.wine.audio_driver == "alsa" {
        append_dll_override(&mut env, "winepulse.drv=d");
    }

    if purpose != EnvPurpose::Tool && game.wine.graphics_driver == "wayland" {
        if variant == WineVariant::Proton {
            env.insert("PROTON_ENABLE_WAYLAND".to_string(), "1".to_string());
        } else {
            env.insert("DISPLAY".to_string(), String::new());
        }
    }

    for entry in game_dll_overrides(game) {
        append_dll_override(&mut env, &entry);
    }

    if game.is_epic() {
        env.insert(
            "LEGENDARY_WRAPPER_EXE".to_string(),
            "C:\\windows\\command\\EpicGamesLauncher.exe".to_string(),
        );
    }

    env.extend(nile_sdk_env(game));

    env.extend(game_env_pairs(game));

    env
}

fn nile_sdk_env(game: &Game) -> Vec<(String, String)> {
    if game.source.kind != SourceKind::Nile || game.source.app_id.is_empty() {
        return Vec::new();
    }
    let sdk = nile::sdk_dir().join("Amazon Games Services");
    if !sdk.exists() {
        return Vec::new();
    }
    let mut out = vec![
        (
            "FUEL_DIR".to_string(),
            sdk.join("Legacy").to_string_lossy().to_string(),
        ),
        (
            "AMAZON_GAMES_SDK_PATH".to_string(),
            sdk.to_string_lossy().to_string(),
        ),
    ];
    if let Some(ids) = nile::product_ids(&game.source.app_id) {
        out.push((
            "AMAZON_GAMES_FUEL_ENTITLEMENT_ID".to_string(),
            ids.entitlement_id,
        ));
        out.push(("AMAZON_GAMES_FUEL_PRODUCT_SKU".to_string(), ids.sku));
    }
    if let Some(name) = nile::read_display_name() {
        out.push(("AMAZON_GAMES_FUEL_DISPLAY_NAME".to_string(), name));
    }
    out
}

fn apply_kv_sets(sets: &[KvSet], ids: &[String], mut apply: impl FnMut(&str, &str)) {
    for id in ids {
        let Some(set) = sets.iter().find(|s| &s.id == id) else {
            continue;
        };
        for pair in &set.vars {
            if !pair.key.trim().is_empty() {
                apply(&pair.key, &pair.value);
            }
        }
    }
}

fn default_game_id(game: &Game) -> String {
    match game.source.kind.umu_store() {
        Some(_) => game.source.app_id.clone(),
        None => format!(
            "umu-{}",
            game.slug()
                .replace(|c: char| !c.is_ascii_alphanumeric(), "")
        ),
    }
}

pub fn proton_app_id(game: &Game) -> Option<String> {
    if !game.uses_wine_prefix()
        || WineVariant::from_version(&game.wine.version) != WineVariant::Proton
    {
        return None;
    }
    let game_id = game_env_pairs(game)
        .into_iter()
        .rev()
        .find_map(|(key, value)| (key == "GAMEID").then_some(value))
        .unwrap_or_else(|| default_game_id(game));
    game_id
        .strip_prefix("umu-")
        .filter(|id| !id.is_empty() && id.chars().all(|c| c.is_alphanumeric() || c == '_'))
        .map(str::to_owned)
}

pub(super) fn game_env_pairs(game: &Game) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    if game.system.pulse_latency {
        pairs.push(("PULSE_LATENCY_MSEC".to_string(), "60".to_string()));
    }
    for (k, v) in &game.launch.env {
        pairs.push((k.clone(), v.clone()));
    }
    if !game.launch.env_sets.is_empty() {
        let ui = AppSettings::load();
        apply_kv_sets(&ui.env_sets, &game.launch.env_sets, |key, value| {
            pairs.push((key.to_string(), value.to_string()));
        });
    }
    pairs
}

fn game_dll_overrides(game: &Game) -> Vec<String> {
    let mut entries: Vec<String> = game
        .wine
        .dll_overrides
        .iter()
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    if !game.wine.dll_override_sets.is_empty() {
        let ui = AppSettings::load();
        apply_kv_sets(&ui.dll_sets, &game.wine.dll_override_sets, |key, value| {
            entries.push(format!("{key}={value}"));
        });
    }
    entries
}

pub fn format_env_as_shell(game: &Game) -> String {
    let mut words: Vec<String> = game_env_pairs(game)
        .into_iter()
        .map(|(k, v)| format!("{k}={}", shell_word(&v)))
        .collect();
    let dlls = game_dll_overrides(game);
    if !dlls.is_empty() {
        words.push(format!("WINEDLLOVERRIDES={}", shell_word(&dlls.join(";"))));
    }
    words.join(" ")
}

pub fn env_overrides(env: &HashMap<String, String>) -> Vec<(&str, &str)> {
    let host: HashMap<String, String> = std::env::vars().collect();
    let mut overrides: Vec<(&str, &str)> = env
        .iter()
        .filter(|(k, v)| host.get(*k) != Some(*v))
        .map(|(k, v)| (k.as_str(), v.as_str()))
        .collect();
    overrides.sort_unstable();
    overrides
}

fn shell_word(value: &str) -> String {
    let plain = !value.is_empty()
        && value
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_-./:,=+@%".contains(c));
    if plain {
        value.to_string()
    } else {
        format!("'{}'", value.replace('\'', r"'\''"))
    }
}

// proton's ntdll loads <dir>/v2/lib{32,64}
fn anticheat_runtime(appid: &str) -> Option<String> {
    let dir = steam_local::get_game_install_dir(appid)?;
    let has_payload = fs_err::read_dir(&dir)
        .ok()?
        .flatten()
        .any(|entry| entry.file_name().to_string_lossy().starts_with('v') && entry.path().is_dir());
    has_payload.then(|| dir.to_string_lossy().into_owned())
}

fn append_dll_override(env: &mut HashMap<String, String>, entry: &str) {
    let existing = env
        .get("WINEDLLOVERRIDES")
        .map(|s| s.as_str())
        .unwrap_or("");
    let new_value = if existing.is_empty() {
        entry.to_string()
    } else {
        format!("{};{}", existing, entry)
    };
    env.insert("WINEDLLOVERRIDES".to_string(), new_value);
}

fn insert_non_empty(env: &mut HashMap<String, String>, key: &str, value: String) {
    if !value.is_empty() {
        env.insert(key.to_string(), value);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn game(version: &str, ntsync: bool) -> Game {
        let mut game = Game::new("Test".to_string(), PathBuf::from("/tmp/test.exe"));
        game.wine.version = version.to_string();
        game.wine.ntsync = ntsync;
        game
    }

    #[test]
    fn test_ntsync_env_for_proton() {
        let enabled = build_env(
            &game("Proton-9-0-4", true),
            WineVariant::Proton,
            Path::new("wine"),
            EnvPurpose::Session,
        );
        assert_eq!(
            enabled.get("PROTON_USE_NTSYNC").map(String::as_str),
            Some("1")
        );
        assert_eq!(
            enabled.get("PROTON_NO_NTSYNC").map(String::as_str),
            Some("0")
        );

        let disabled = build_env(
            &game("Proton-9-0-4", false),
            WineVariant::Proton,
            Path::new("wine"),
            EnvPurpose::Session,
        );
        assert_eq!(
            disabled.get("PROTON_USE_NTSYNC").map(String::as_str),
            Some("0")
        );
        assert_eq!(
            disabled.get("PROTON_NO_NTSYNC").map(String::as_str),
            Some("1")
        );
    }

    #[test]
    fn test_ntsync_env_not_added_for_non_proton() {
        let inherited_use = std::env::var_os("PROTON_USE_NTSYNC").is_some();
        let inherited_no = std::env::var_os("PROTON_NO_NTSYNC").is_some();
        let env = build_env(
            &game("wine-ge-9-5", true),
            WineVariant::Runner,
            Path::new("wine"),
            EnvPurpose::Session,
        );

        if !inherited_use {
            assert!(!env.contains_key("PROTON_USE_NTSYNC"));
        }
        if !inherited_no {
            assert!(!env.contains_key("PROTON_NO_NTSYNC"));
        }
    }

    #[test]
    fn test_anticheat_env_not_added_for_non_proton() {
        let inherited_be = std::env::var_os("PROTON_BATTLEYE_RUNTIME").is_some();
        let inherited_eac = std::env::var_os("PROTON_EAC_RUNTIME").is_some();
        let mut game = game("wine-ge-9-5", false);
        game.wine.battleye = true;
        game.wine.easyanticheat = true;
        let env = build_env(
            &game,
            WineVariant::Runner,
            Path::new("wine"),
            EnvPurpose::Session,
        );

        if !inherited_be {
            assert!(!env.contains_key("PROTON_BATTLEYE_RUNTIME"));
        }
        if !inherited_eac {
            assert!(!env.contains_key("PROTON_EAC_RUNTIME"));
        }
    }
}
