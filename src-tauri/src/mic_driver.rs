//! Installs and removes the Chat Mic driver, a copy of which ships inside the app.
//!
//! macOS loads audio drivers from /Library/Audio/Plug-Ins/HAL, which only an administrator
//! may change, and only when its audio server starts. So both steps ask for the password
//! through macOS's own prompt and then restart the audio server. Sound on the Mac stops
//! for a second while it does.

use std::path::Path;
use std::process::Command;

use serde::Serialize;

/// The driver's folder name, in the app's resources and once installed.
pub const BUNDLE_NAME: &str = "GoXLRSplitMic.driver";
const INSTALLED: &str = "/Library/Audio/Plug-Ins/HAL/GoXLRSplitMic.driver";
const HAL_DIR: &str = "/Library/Audio/Plug-Ins/HAL/";
/// What osascript reports when the user presses Cancel in the password prompt.
const USER_CANCELLED: &str = "(-128)";

/// The installed driver, measured against the copy inside the app.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DriverState {
    Missing,
    /// Installed, but another version than the app carries, or not loaded yet: install again.
    Outdated,
    Ready,
}

/// `loaded` is whether the audio server has the driver's mic. An older driver may not be
/// allowed as the default input, so only the app's own version counts as ready.
pub fn state(bundled: &Path, loaded: bool) -> DriverState {
    judge(
        bundle_version(Path::new(INSTALLED)).as_deref(),
        bundle_version(bundled).as_deref(),
        loaded,
    )
}

fn judge(installed: Option<&str>, bundled: Option<&str>, loaded: bool) -> DriverState {
    match (installed, bundled) {
        (None, _) => DriverState::Missing,
        (Some(have), Some(carried)) if have != carried => DriverState::Outdated,
        _ if !loaded => DriverState::Outdated,
        _ => DriverState::Ready,
    }
}

/// CFBundleVersion from a bundle's Info.plist, which the driver build writes as plain XML.
fn bundle_version(bundle: &Path) -> Option<String> {
    let plist = std::fs::read_to_string(bundle.join("Contents/Info.plist")).ok()?;
    let after_key = plist.split("<key>CFBundleVersion</key>").nth(1)?;
    let value = after_key
        .split("<string>")
        .nth(1)?
        .split("</string>")
        .next()?;
    Some(value.trim().to_string())
}

#[derive(Debug, thiserror::Error)]
pub enum MicDriverError {
    #[error("This copy of GoXLR Split has no Chat Mic driver inside it.")]
    NotBundled,
    #[error("Cancelled. Nothing was changed.")]
    Cancelled,
    #[error("macOS did not let the Chat Mic driver change: {0}")]
    Failed(String),
}

/// Copies the driver in place, replacing an older copy, and restarts the audio server.
pub fn install(bundled: &Path) -> Result<(), MicDriverError> {
    if !bundled.join("Contents").is_dir() {
        return Err(MicDriverError::NotBundled);
    }
    // The path goes to the script as an argument and is quoted there, never pasted into it.
    as_admin(
        &format!(
            "\"/bin/rm -rf {INSTALLED} && /bin/cp -R \" & quoted form of (item 1 of argv) & \" {HAL_DIR} && /usr/bin/killall coreaudiod\""
        ),
        "GoXLR Split wants to add its Chat Mic.",
        Some(bundled),
    )
}

/// Takes the driver away and restarts the audio server.
pub fn remove() -> Result<(), MicDriverError> {
    as_admin(
        &format!("\"/bin/rm -rf {INSTALLED} && /usr/bin/killall coreaudiod\""),
        "GoXLR Split wants to remove its Chat Mic.",
        None,
    )
}

/// Runs `command`, an AppleScript string expression, as a shell command with the
/// administrator's password, which macOS asks for with `prompt`.
fn as_admin(command: &str, prompt: &str, argument: Option<&Path>) -> Result<(), MicDriverError> {
    let mut osascript = Command::new("/usr/bin/osascript");
    osascript
        .arg("-e")
        .arg("on run argv")
        .arg("-e")
        .arg(format!(
            "do shell script {command} with prompt \"{prompt}\" with administrator privileges"
        ))
        .arg("-e")
        .arg("end run");
    if let Some(path) = argument {
        osascript.arg(path);
    }
    let output = osascript
        .output()
        .map_err(|e| MicDriverError::Failed(e.to_string()))?;
    if output.status.success() {
        return Ok(());
    }
    let message = String::from_utf8_lossy(&output.stderr).trim().to_string();
    if message.contains(USER_CANCELLED) {
        Err(MicDriverError::Cancelled)
    } else {
        Err(MicDriverError::Failed(message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_apps_own_loaded_version_is_ready() {
        assert_eq!(judge(None, Some("0.2.0"), false), DriverState::Missing);
        assert_eq!(
            judge(Some("0.1.0"), Some("0.2.0"), true),
            DriverState::Outdated
        );
        assert_eq!(
            judge(Some("0.2.0"), Some("0.2.0"), false),
            DriverState::Outdated
        );
        assert_eq!(
            judge(Some("0.2.0"), Some("0.2.0"), true),
            DriverState::Ready
        );
        // A development build without the driver inside trusts what is installed.
        assert_eq!(judge(Some("0.1.0"), None, true), DriverState::Ready);
    }

    #[test]
    fn a_missing_bundle_is_refused_before_any_prompt() {
        let missing = Path::new("/nonexistent/GoXLRSplitMic.driver");
        assert!(matches!(install(missing), Err(MicDriverError::NotBundled)));
    }
}
