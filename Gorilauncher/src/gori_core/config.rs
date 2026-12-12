use std::{fs, path::{Path, PathBuf}};
use std::collections::HashSet;
use serde::{Deserialize, Serialize};
use std::fs::read_to_string;

use reqwest::blocking::get;

use crate::Gorilauncher;

#[derive(Debug, Serialize, Deserialize, Clone)]
pub struct Mod {
    pub name: String,
    pub desc: String,
    pub download_link: String,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct Config {
    pub game_dir: String,
    pub load_mods: bool,
    pub installed_mods: Vec<String>
}

pub fn load_config() -> Result<Config, String>{
    let settings_path = Path::new("settings.json");
    let yaml_data = read_to_string(settings_path)
        .map_err(|e| format!("Failed to read {}: {e}", settings_path.display()))?;

    serde_json::from_str(&yaml_data)
        .map_err(|e| format!("Failed to parse {}: {e}", settings_path.display()))
}

pub fn save_config(config: &Config) -> Result<(), String> {
    let settings_path = Path::new("settings.json");
    let json = serde_json::to_vec_pretty(config)
        .map_err(|e| format!("Failed to serialize settings: {e}"))?;

    fs::write(settings_path, json)
        .map_err(|e| format!("Failed to write {}: {e}", settings_path.display()))
}

pub fn read_mod_file() -> Result<Vec<Mod>, String> {
    let mod_file = get("https://raw.githubusercontent.com/imarustacean/Gorilauncher/refs/heads/main/mods.json")
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to download mod list: {e}"))?
        .text()
        .map_err(|e| format!("Failed to read mod list response: {e}"))?;

    serde_json::from_str(&mod_file).map_err(|e| format!("Failed to parse mod list: {e}"))
}

pub fn reconcile_installed_mods(config: &mut Config, mods: &[Mod]) -> Result<(), String> {
    let plugins_dir = Path::new(&config.game_dir).join("BepInEx").join("plugins");
    let previous_installed_mods = config.installed_mods.clone();
    let mut candidates = HashSet::new();

    candidates.extend(config.installed_mods.iter().cloned());
    candidates.extend(mods.iter().map(|mod_info| mod_info.name.clone()));

    let mut installed_on_disk = HashSet::new();
    for name in candidates {
        let mod_path = plugins_dir.join(format!("{name}.dll"));
        match fs::metadata(&mod_path) {
            Ok(metadata) if metadata.is_file() => {
                installed_on_disk.insert(name);
            }
            Ok(_) => {}
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
            Err(error) => {
                return Err(format!("Failed to check mod file at {}: {error}", mod_path.display()));
            }
        }
    }

    let mut reconciled_names = HashSet::new();
    config.installed_mods.retain(|name| {
        installed_on_disk.contains(name) && reconciled_names.insert(name.clone())
    });

    for mod_info in mods {
        if installed_on_disk.contains(&mod_info.name)
            && reconciled_names.insert(mod_info.name.clone())
        {
            config.installed_mods.push(mod_info.name.clone());
        }
    }

    if config.installed_mods != previous_installed_mods {
        if let Err(error) = save_config(config) {
            config.installed_mods = previous_installed_mods;
            return Err(error);
        }
    }

    Ok(())
}

pub fn download_mod(launcher: &Gorilauncher, name: &str) -> Result<(), String> {
    let mod_info = launcher.mods.iter().find(|item| item.name == name)
        .ok_or_else(|| format!("Mod '{name}' was not found in the mod list"))?;

    let response = reqwest::blocking::get(&mod_info.download_link)
        .and_then(|response| response.error_for_status())
        .map_err(|e| format!("Failed to download mod '{name}': {e}"))?;

    let bytes = response
        .bytes()
        .map_err(|e| format!("Failed to read mod '{name}' download: {e}"))?;
    
    let plugins_dir = Path::new(&launcher.config.game_dir).join("BepInEx").join("plugins");
    
    fs::create_dir_all(&plugins_dir)
        .map_err(|e| format!("Failed to create {}: {e}", plugins_dir.display()))?;
    
    let mod_path = plugins_dir.join(format!("{name}.dll"));
    
    fs::write(&mod_path, &bytes).map_err(|e| format!("Failed to install mod '{name}' at {}: {e}", mod_path.display()))
}

pub fn remove_mod(launcher: &mut Gorilauncher, name: &str) -> Result<(), String> {
    if !launcher.mods.iter().any(|item| item.name == name) {
        return Err(format!("Mod '{name}' was not found in the mod list"));
    }

    let mod_path: PathBuf = Path::new(&launcher.config.game_dir).join("BepInEx").join("plugins").join(format!("{name}.dll"));
    fs::remove_file(&mod_path).map_err(|e| format!("Failed to remove mod '{name}' at {}: {e}", mod_path.display()))?;

    let previous_installed_mods = launcher.config.installed_mods.clone();
    launcher.config.installed_mods.retain(|installed| installed != name);
    
    if let Err(error) = save_config(&launcher.config) {
        launcher.config.installed_mods = previous_installed_mods;
        return Err(error);
    }
    
    Ok(())
}
