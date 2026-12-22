//! The person's settings file.

use std::collections::BTreeMap;
use std::ffi::OsString;
use std::path::{Path, PathBuf};
use wb_host::secrets::{Binding, PersonSettings, read_settings};

/// Where the settings are when no file is named: `$XDG_CONFIG_HOME/wb/settings.json`, else
/// `~/.config/wb/settings.json`. A relative folder is not the person's, so it is passed over.
pub fn settings_path(env: &dyn Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let folder = |name: &str| env(name).map(PathBuf::from).filter(|p| p.is_absolute());
    let config = folder("XDG_CONFIG_HOME").or_else(|| folder("HOME").map(|h| h.join(".config")))?;
    Some(config.join("wb").join("settings.json"))
}

/// What the settings say of each secret, as [`load_settings`] reads them.
pub fn load(named: Option<&Path>, env: &dyn Fn(&str) -> Option<OsString>) -> Result<BTreeMap<String, Binding>, String> {
    load_settings(named, env).map(|s| s.secrets)
}

/// The settings: the file `named`, else the default one, which may be missing.
pub fn load_settings(named: Option<&Path>, env: &dyn Fn(&str) -> Option<OsString>) -> Result<PersonSettings, String> {
    let Some(path) = named.map(Path::to_path_buf).or_else(|| settings_path(env)) else {
        return Ok(PersonSettings::default());
    };
    let refused = |why: String| format!("the settings `{}`: {why}", path.display());
    match std::fs::read_to_string(&path) {
        Ok(text) => read_settings(&text).map_err(refused),
        Err(e) if named.is_none() && e.kind() == std::io::ErrorKind::NotFound => Ok(PersonSettings::default()),
        Err(e) => Err(refused(format!("cannot be read: {e}"))),
    }
}
