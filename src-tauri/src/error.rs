use crate::mic_driver::MicDriverError;
use crate::router::RouterError;
use crate::settings::SettingsError;
use crate::split::SplitError;
use crate::utility::UtilityError;

#[derive(Debug, thiserror::Error)]
pub enum AppError {
    #[error("{0}")]
    Split(#[from] SplitError),
    #[error("{0}")]
    Settings(#[from] SettingsError),
    #[error("{0}")]
    Router(#[from] RouterError),
    #[error("{0}")]
    Utility(#[from] UtilityError),
    #[error("{0}")]
    MicDriver(#[from] MicDriverError),
    #[error("{0} is not something this window can change.")]
    NotAllowed(String),
    #[error("Could not change the start at login setting: {0}")]
    Autostart(String),
    #[error(transparent)]
    Tauri(#[from] tauri::Error),
}

impl serde::Serialize for AppError {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
