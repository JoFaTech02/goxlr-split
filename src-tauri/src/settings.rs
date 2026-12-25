//! The user's settings, kept in a small JSON file.

use std::fs;
use std::io::ErrorKind;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::sleep::Before;
use crate::stand_in::Memory;
use crate::utility::FaderPlace;

const FILE_NAME: &str = "settings.json";

/// One app sent somewhere other than System.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Route {
    pub bundle_id: String,
    /// Kept so the app can be shown by name while it is not running.
    pub name: String,
    /// The label of one of the split outputs: Game, Chat, Music or Sample.
    pub channel: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Recreate or repair the devices whenever the Mac's device list changes.
    pub keep_devices: bool,
    /// Keep System as the Mac's output and Chat Mic as the Mac's input.
    /// Off until asked for: changing someone's defaults is theirs to decide.
    pub use_defaults: bool,
    pub routes: Vec<Route>,
    /// Bundle IDs whose routing suggestion the user declined.
    pub dismissed_suggestions: Vec<String>,
    /// Offer a fader for apps like Discord and Spotify.
    pub suggestions: bool,
    /// List apps that are open but silent, instead of folding them into one line.
    pub show_quiet_apps: bool,
    /// "light", "dark", or "system" to follow the Mac.
    pub theme: String,
    /// Show live sound on the bars: app levels on the outputs, the mic level on the mic.
    pub live_levels: bool,
    /// Where the app lives: "menu-bar", "dock" or "both".
    pub show_in: String,
    /// What the Mac's defaults go back to while the GoXLR is unplugged.
    pub mac_devices: Memory,
    /// Start the GoXLR Utility along with this app, once the GoXLR is there.
    pub open_utility: bool,
    /// Put the desk to sleep when the Mac sleeps, and wake it when somebody is back.
    pub sleep_with_mac: bool,
    /// The faders as the Utility last had them, for the window to show while it is closed.
    pub faders: Vec<FaderPlace>,
    /// What Wake goes back to, while the desk sleeps.
    pub asleep: Option<Before>,
}

pub const PLACES: [&str; 3] = ["menu-bar", "dock", "both"];

pub const THEMES: [&str; 3] = ["light", "dark", "system"];

impl Default for Settings {
    fn default() -> Self {
        Self {
            keep_devices: true,
            use_defaults: false,
            routes: Vec::new(),
            dismissed_suggestions: Vec::new(),
            suggestions: true,
            show_quiet_apps: false,
            theme: "light".to_string(),
            live_levels: true,
            show_in: "menu-bar".to_string(),
            mac_devices: Memory::default(),
            open_utility: true,
            sleep_with_mac: false,
            faders: Vec::new(),
            asleep: None,
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum SettingsError {
    #[error("Could not save the settings to {path}: {source}")]
    Write {
        path: String,
        source: std::io::Error,
    },
}

pub struct SettingsStore {
    dir: PathBuf,
}

impl SettingsStore {
    pub fn new(dir: PathBuf) -> Self {
        Self { dir }
    }

    fn path(&self) -> PathBuf {
        self.dir.join(FILE_NAME)
    }

    /// A missing or unreadable file means defaults; the app must always start.
    pub fn load(&self) -> Settings {
        match fs::read_to_string(self.path()) {
            Ok(text) => serde_json::from_str(&text).unwrap_or_default(),
            Err(e) if e.kind() == ErrorKind::NotFound => Settings::default(),
            Err(e) => {
                eprintln!("Could not read {}: {e}", self.path().display());
                Settings::default()
            }
        }
    }

    pub fn save(&self, settings: &Settings) -> Result<(), SettingsError> {
        let path = self.path();
        let fail = |source| SettingsError::Write {
            path: path.display().to_string(),
            source,
        };
        fs::create_dir_all(&self.dir).map_err(fail)?;
        let text = serde_json::to_string_pretty(settings).map_err(|e| fail(e.into()))?;
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, text).map_err(fail)?;
        fs::rename(&tmp, &path).map_err(fail)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stand_in::Side;

    #[test]
    fn defaults_to_keeping_devices_when_there_is_no_file() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().join("not-created-yet"));
        assert_eq!(store.load(), Settings::default());
        assert!(store.load().keep_devices);
        assert!(!store.load().use_defaults);
    }

    #[test]
    fn saves_and_loads_back() {
        let dir = tempfile::tempdir().unwrap();
        let store = SettingsStore::new(dir.path().to_path_buf());
        let changed = Settings {
            keep_devices: false,
            use_defaults: true,
            routes: vec![Route {
                bundle_id: "com.spotify.client".into(),
                name: "Spotify".into(),
                channel: "Music".into(),
            }],
            dismissed_suggestions: vec!["com.apple.FaceTime".into()],
            suggestions: false,
            show_quiet_apps: true,
            theme: "dark".to_string(),
            live_levels: false,
            show_in: "both".to_string(),
            mac_devices: Memory {
                output: Side::default(),
                input: Side {
                    before: Some("usb-mic".into()),
                    standing_in: Some("usb-mic".into()),
                    on_goxlr: false,
                },
            },
            open_utility: false,
            sleep_with_mac: true,
            faders: vec![FaderPlace {
                channel: "Music".into(),
                fader: "B".into(),
                name: Some("Spotify".into()),
            }],
            asleep: Some(Before {
                serial: "S1".into(),
                profile: "Streaming".into(),
            }),
        };
        store.save(&changed).unwrap();
        assert_eq!(store.load(), changed);
        assert!(!dir.path().join("settings.json.tmp").exists());
    }

    #[test]
    fn a_file_from_an_older_version_keeps_what_it_has() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE_NAME), r#"{ "keepDevices": false }"#).unwrap();
        let store = SettingsStore::new(dir.path().to_path_buf());
        let loaded = store.load();
        assert!(!loaded.keep_devices);
        assert!(!loaded.use_defaults);
        assert!(loaded.open_utility);
        assert!(!loaded.sleep_with_mac);
        assert_eq!(loaded.asleep, None);
    }

    #[test]
    fn a_broken_file_falls_back_to_defaults() {
        let dir = tempfile::tempdir().unwrap();
        fs::write(dir.path().join(FILE_NAME), "{ not json").unwrap();
        let store = SettingsStore::new(dir.path().to_path_buf());
        assert_eq!(store.load(), Settings::default());
    }
}
