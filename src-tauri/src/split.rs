//! Which devices should exist, which do, and what to do about the difference.
//!
//! The GoXLR shows up on macOS as one device with 10 outputs and 23 inputs.
//! Each split device is an aggregate that wraps it and prefers one stereo pair,
//! which is how the GoXLR Utility does it too. The Utility cannot on macOS 27:
//! it looks the GoXLR up under IOAudioEngine, which no longer exists there.

use serde::Serialize;

use crate::coreaudio::{self, Direction, Snapshot};

/// Not the Utility's prefix: it destroys everything under its own on every start.
const UID_PREFIX: &str = "goxlr-fix::Aggregate::";
const GOXLR_UID_MARKER: &str = "TC-Helicon:GoXLR";
/// What the Mac should use when an app does not choose: like Windows' default
/// device (System) and default communication mic (Chat Mic).
pub const DEFAULT_OUTPUT_LABEL: &str = "System";
const DEFAULT_INPUT_LABEL: &str = "Chat Mic";
/// GoXLR Split's own mic driver. Apps built on Chromium (Discord) read only the first two
/// channels of an input, so an aggregate cannot give them the Chat Mic. When the driver is
/// installed its mic is the Chat Mic, and the aggregate of that name is not made.
pub const CHAT_MIC_DRIVER_UID: &str = "goxlr-split::ChatMic";

pub struct Spec {
    pub label: &'static str,
    pub direction: Direction,
    pub pair: (u32, u32),
}

/// As the device names its own channels (kAudioObjectPropertyElementName).
pub const SPECS: [Spec; 8] = [
    Spec::output("System", (1, 2)),
    Spec::output("Game", (3, 4)),
    Spec::output("Chat", (5, 6)),
    Spec::output("Music", (7, 8)),
    Spec::output("Sample", (9, 10)),
    Spec::input("Stream Mix", (1, 2)),
    Spec::input("Chat Mic", (3, 4)),
    Spec::input("Sampler", (5, 6)),
];

impl Spec {
    const fn output(label: &'static str, pair: (u32, u32)) -> Self {
        Self {
            label,
            direction: Direction::Output,
            pair,
        }
    }

    const fn input(label: &'static str, pair: (u32, u32)) -> Self {
        Self {
            label,
            direction: Direction::Input,
            pair,
        }
    }

    pub fn uid(&self) -> String {
        format!("{UID_PREFIX}{}", self.label.replace(' ', ""))
    }

    /// The Utility's sampler finds its devices by these names, so keep the shape.
    pub fn device_name(&self, goxlr_name: &str) -> String {
        format!("{} ({goxlr_name})", self.label)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum DeviceState {
    Ok,
    Missing,
    /// Wraps a GoXLR UID that is gone. The UID holds the USB port, so moving
    /// the cable to another port causes this.
    Stale,
    WrongChannels,
    /// Exists, but no GoXLR is connected to check it against.
    Offline,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitDevice {
    pub label: &'static str,
    pub direction: &'static str,
    pub left: u32,
    pub right: u32,
    pub state: DeviceState,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    pub goxlr: Option<String>,
    pub devices: Vec<SplitDevice>,
    /// Names of the Mac's current default devices, as System Settings shows them.
    pub default_output: Option<String>,
    pub default_input: Option<String>,
    /// True when those are our System and Chat Mic.
    pub defaults_are_ours: bool,
}

/// The ids of the Mac's default output and input device.
#[derive(Debug, Clone, Copy, Default)]
pub struct DefaultIds {
    pub output: Option<coreaudio::DeviceId>,
    pub input: Option<coreaudio::DeviceId>,
}

#[derive(Debug, thiserror::Error)]
pub enum SplitError {
    #[error("No GoXLR found. Check that it is plugged in and powered.")]
    NoGoxlr,
    #[error("macOS refused to create {label} (CoreAudio error {status}).")]
    Create { label: &'static str, status: i32 },
    #[error("macOS refused to remove {name} (CoreAudio error {status}).")]
    Remove { name: String, status: i32 },
    #[error("macOS refused to set the channels for {label} (CoreAudio error {status}).")]
    Channels { label: &'static str, status: i32 },
    #[error("{label} does not exist yet. Create the devices first.")]
    DefaultMissing { label: &'static str },
    #[error("macOS refused to make {label} the default (CoreAudio error {status}).")]
    SetDefault { label: &'static str, status: i32 },
}

fn is_ours(snapshot: &Snapshot) -> bool {
    snapshot.uid.starts_with(UID_PREFIX)
}

/// Worthless without the GoXLR: the GoXLR itself, a split device or the driver's mic.
pub fn needs_goxlr(snapshot: &Snapshot) -> bool {
    is_ours(snapshot)
        || snapshot.uid == CHAT_MIC_DRIVER_UID
        || snapshot.uid.contains(GOXLR_UID_MARKER)
}

/// The device that should be the Mac's default this way: System or Chat Mic.
pub fn default_for(direction: Direction, snapshots: &[Snapshot]) -> Option<&Snapshot> {
    let label = match direction {
        Direction::Output => DEFAULT_OUTPUT_LABEL,
        Direction::Input => DEFAULT_INPUT_LABEL,
    };
    device_for(label, snapshots)
}

pub fn find_goxlr(snapshots: &[Snapshot]) -> Option<&Snapshot> {
    snapshots
        .iter()
        .filter(|s| !s.dead)
        .find(|s| s.uid.contains(GOXLR_UID_MARKER) && s.sub_devices.is_empty() && !is_ours(s))
}

pub fn goxlr_present() -> bool {
    find_goxlr(&coreaudio::snapshots()).is_some()
}

fn driver_mic(snapshots: &[Snapshot]) -> Option<&Snapshot> {
    snapshots.iter().find(|s| s.uid == CHAT_MIC_DRIVER_UID)
}

/// True when the mic driver is installed and the audio server has loaded it.
pub fn mic_driver_loaded() -> bool {
    driver_mic(&coreaudio::snapshots()).is_some()
}

/// The driver's mic stands in for this spec's aggregate.
fn is_replaced(spec: &Spec, snapshots: &[Snapshot]) -> bool {
    spec.label == DEFAULT_INPUT_LABEL && driver_mic(snapshots).is_some()
}

/// The device that plays the part of the split device `label`.
fn device_for<'a>(label: &str, snapshots: &'a [Snapshot]) -> Option<&'a Snapshot> {
    let spec = spec_labelled(label)?;
    if is_replaced(spec, snapshots) {
        return driver_mic(snapshots);
    }
    snapshots.iter().find(|s| s.uid == spec.uid())
}

pub fn state_of(spec: &Spec, goxlr_uid: Option<&str>, snapshots: &[Snapshot]) -> DeviceState {
    if is_replaced(spec, snapshots) {
        return if goxlr_uid.is_some() {
            DeviceState::Ok
        } else {
            DeviceState::Offline
        };
    }
    let Some(device) = snapshots.iter().find(|s| s.uid == spec.uid()) else {
        return DeviceState::Missing;
    };
    let Some(goxlr_uid) = goxlr_uid else {
        return DeviceState::Offline;
    };
    if !device.sub_devices.iter().any(|uid| uid == goxlr_uid) {
        return DeviceState::Stale;
    }
    let pair = match spec.direction {
        Direction::Output => device.output_pair,
        Direction::Input => device.input_pair,
    };
    if pair == Some(spec.pair) {
        DeviceState::Ok
    } else {
        DeviceState::WrongChannels
    }
}

fn spec_labelled(label: &str) -> Option<&'static Spec> {
    SPECS.iter().find(|spec| spec.label == label)
}

fn is_default(label: &str, default: Option<coreaudio::DeviceId>, snapshots: &[Snapshot]) -> bool {
    device_for(label, snapshots).is_some_and(|device| Some(device.id) == default)
}

pub fn status_from(snapshots: &[Snapshot], defaults: DefaultIds) -> Status {
    let goxlr = find_goxlr(snapshots);
    let goxlr_uid = goxlr.map(|g| g.uid.as_str());
    let name_of = |id: Option<coreaudio::DeviceId>| {
        snapshots
            .iter()
            .find(|s| Some(s.id) == id)
            .map(|s| s.name.clone())
    };
    Status {
        default_output: name_of(defaults.output),
        default_input: name_of(defaults.input),
        defaults_are_ours: is_default(DEFAULT_OUTPUT_LABEL, defaults.output, snapshots)
            && is_default(DEFAULT_INPUT_LABEL, defaults.input, snapshots),
        goxlr: goxlr.map(|g| g.name.clone()),
        devices: SPECS
            .iter()
            .map(|spec| SplitDevice {
                label: spec.label,
                direction: match spec.direction {
                    Direction::Output => "output",
                    Direction::Input => "input",
                },
                left: spec.pair.0,
                right: spec.pair.1,
                state: state_of(spec, goxlr_uid, snapshots),
            })
            .collect(),
    }
}

pub fn status() -> Status {
    let defaults = DefaultIds {
        output: coreaudio::default_device(Direction::Output),
        input: coreaudio::default_device(Direction::Input),
    };
    status_from(&coreaudio::snapshots(), defaults)
}

/// Makes System the Mac's output and Chat Mic the Mac's input.
pub fn apply_defaults() -> Result<Status, SplitError> {
    let snapshots = coreaudio::snapshots();
    for (label, direction) in [
        (DEFAULT_OUTPUT_LABEL, Direction::Output),
        (DEFAULT_INPUT_LABEL, Direction::Input),
    ] {
        let device = device_for(label, &snapshots).ok_or(SplitError::DefaultMissing { label })?;
        coreaudio::set_default_device(direction, device.id)
            .map_err(|status| SplitError::SetDefault { label, status })?;
    }
    Ok(status())
}

/// Creates what is missing and repairs what is wrong. Healthy devices are left
/// alone, so an app that is playing through one is not interrupted.
///
/// macOS moves its defaults elsewhere when a default device disappears, so with
/// `restore_defaults` they are put back whenever a device had to be made again.
pub fn ensure(restore_defaults: bool) -> Result<Status, SplitError> {
    let snapshots = coreaudio::snapshots();
    let goxlr = find_goxlr(&snapshots).ok_or(SplitError::NoGoxlr)?;
    let mut made_any = false;

    for spec in &SPECS {
        if is_replaced(spec, &snapshots) {
            continue;
        }
        let existing = snapshots.iter().find(|s| s.uid == spec.uid());
        match state_of(spec, Some(&goxlr.uid), &snapshots) {
            DeviceState::Ok | DeviceState::Offline => {}
            DeviceState::WrongChannels => {
                if let Some(device) = existing {
                    set_channels(spec, device.id)?;
                }
            }
            DeviceState::Stale => {
                if let Some(device) = existing {
                    remove(device)?;
                }
                create(spec, goxlr)?;
                made_any = true;
            }
            DeviceState::Missing => {
                create(spec, goxlr)?;
                made_any = true;
            }
        }
    }
    if made_any && restore_defaults {
        apply_defaults()?;
    }
    retire_replaced(restore_defaults)
}

/// Removes the Chat Mic aggregate once the driver's mic has taken its place: two devices
/// called Chat Mic, one of them without the mic for Discord, would only confuse. Runs whether
/// or not the devices are kept in place, since it is the driver that replaces it.
pub fn retire_replaced(restore_defaults: bool) -> Result<Status, SplitError> {
    let snapshots = coreaudio::snapshots();
    let mut removed = false;
    for spec in SPECS.iter().filter(|spec| is_replaced(spec, &snapshots)) {
        if let Some(device) = snapshots.iter().find(|s| s.uid == spec.uid()) {
            remove(device)?;
            removed = true;
        }
    }
    // macOS moved the default input when its device went away. Without the GoXLR it stays moved.
    if removed && restore_defaults && find_goxlr(&snapshots).is_some() {
        return apply_defaults();
    }
    Ok(status())
}

pub fn remove_all() -> Result<Status, SplitError> {
    for device in coreaudio::snapshots().iter().filter(|s| is_ours(s)) {
        remove(device)?;
    }
    Ok(status())
}

fn create(spec: &Spec, goxlr: &Snapshot) -> Result<(), SplitError> {
    let id = coreaudio::create_aggregate(&spec.device_name(&goxlr.name), &spec.uid(), &goxlr.uid)
        .map_err(|status| SplitError::Create {
        label: spec.label,
        status,
    })?;
    set_channels(spec, id)
}

fn set_channels(spec: &Spec, id: coreaudio::DeviceId) -> Result<(), SplitError> {
    coreaudio::set_stereo_pair(id, spec.direction, spec.pair).map_err(|status| {
        SplitError::Channels {
            label: spec.label,
            status,
        }
    })
}

fn remove(device: &Snapshot) -> Result<(), SplitError> {
    coreaudio::destroy_aggregate(device.id).map_err(|status| SplitError::Remove {
        name: device.name.clone(),
        status,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    const GOXLR_UID: &str = "AppleUSBAudioEngine:TC-Helicon:GoXLR:1100000:1,2";

    fn goxlr() -> Snapshot {
        Snapshot {
            id: 10,
            uid: GOXLR_UID.into(),
            name: "GoXLR".into(),
            sub_devices: vec![],
            output_pair: Some((1, 2)),
            input_pair: Some((1, 2)),
            ..Snapshot::default()
        }
    }

    fn split(label: &str, wraps: &str, output: (u32, u32), input: (u32, u32)) -> Snapshot {
        Snapshot {
            id: 20,
            uid: format!("{UID_PREFIX}{}", label.replace(' ', "")),
            name: format!("{label} (GoXLR)"),
            sub_devices: vec![wraps.into()],
            output_pair: Some(output),
            input_pair: Some(input),
            ..Snapshot::default()
        }
    }

    fn spec(label: &str) -> &'static Spec {
        SPECS.iter().find(|s| s.label == label).unwrap()
    }

    #[test]
    fn uid_drops_spaces_and_keeps_our_prefix() {
        assert_eq!(spec("Chat Mic").uid(), "goxlr-fix::Aggregate::ChatMic");
    }

    #[test]
    fn names_match_what_the_utility_sampler_searches_for() {
        assert_eq!(spec("Sample").device_name("GoXLR"), "Sample (GoXLR)");
        assert_eq!(spec("Sampler").device_name("GoXLR"), "Sampler (GoXLR)");
    }

    #[test]
    fn finds_the_physical_goxlr_and_not_a_split_device() {
        let snapshots = [split("Chat", GOXLR_UID, (5, 6), (1, 2)), goxlr()];
        assert_eq!(find_goxlr(&snapshots).map(|g| g.id), Some(10));
    }

    #[test]
    fn a_foreign_aggregate_wrapping_the_goxlr_is_not_the_goxlr() {
        let mut foreign = goxlr();
        foreign.uid = "GoXLR-Utility::Aggregate::TC-Helicon:GoXLR::Chat".into();
        foreign.sub_devices = vec![GOXLR_UID.into()];
        assert!(find_goxlr(&[foreign]).is_none());
    }

    #[test]
    fn an_unplugged_goxlr_still_on_the_list_is_gone() {
        let mut dead = goxlr();
        dead.dead = true;
        assert!(find_goxlr(&[dead]).is_none());
    }

    #[test]
    fn missing_when_no_device_has_the_uid() {
        assert_eq!(
            state_of(spec("Chat"), Some(GOXLR_UID), &[goxlr()]),
            DeviceState::Missing
        );
    }

    #[test]
    fn ok_when_it_wraps_the_goxlr_on_the_right_pair() {
        let snapshots = [goxlr(), split("Chat", GOXLR_UID, (5, 6), (1, 2))];
        assert_eq!(
            state_of(spec("Chat"), Some(GOXLR_UID), &snapshots),
            DeviceState::Ok
        );
    }

    #[test]
    fn inputs_are_judged_on_the_input_pair() {
        let right = [goxlr(), split("Chat Mic", GOXLR_UID, (1, 2), (3, 4))];
        let wrong = [goxlr(), split("Chat Mic", GOXLR_UID, (3, 4), (1, 2))];
        assert_eq!(
            state_of(spec("Chat Mic"), Some(GOXLR_UID), &right),
            DeviceState::Ok
        );
        assert_eq!(
            state_of(spec("Chat Mic"), Some(GOXLR_UID), &wrong),
            DeviceState::WrongChannels
        );
    }

    #[test]
    fn stale_when_the_goxlr_moved_to_another_port() {
        let old_port = "AppleUSBAudioEngine:TC-Helicon:GoXLR:2100000:1,2";
        let snapshots = [goxlr(), split("Music", old_port, (7, 8), (1, 2))];
        assert_eq!(
            state_of(spec("Music"), Some(GOXLR_UID), &snapshots),
            DeviceState::Stale
        );
    }

    #[test]
    fn offline_when_the_device_exists_but_the_goxlr_is_unplugged() {
        let snapshots = [split("Music", GOXLR_UID, (7, 8), (1, 2))];
        assert_eq!(
            state_of(spec("Music"), None, &snapshots),
            DeviceState::Offline
        );
    }

    #[test]
    fn defaults_are_ours_only_when_both_point_at_system_and_chat_mic() {
        let mut system = split("System", GOXLR_UID, (1, 2), (1, 2));
        system.id = 21;
        let mut chat_mic = split("Chat Mic", GOXLR_UID, (1, 2), (3, 4));
        chat_mic.id = 22;
        let snapshots = [goxlr(), system, chat_mic];

        let both = DefaultIds {
            output: Some(21),
            input: Some(22),
        };
        let status = status_from(&snapshots, both);
        assert!(status.defaults_are_ours);
        assert_eq!(status.default_output.as_deref(), Some("System (GoXLR)"));
        assert_eq!(status.default_input.as_deref(), Some("Chat Mic (GoXLR)"));

        // The raw GoXLR as input is the Stream Mix: the case this setting exists to fix.
        let raw_input = DefaultIds {
            output: Some(21),
            input: Some(10),
        };
        assert!(!status_from(&snapshots, raw_input).defaults_are_ours);
    }

    fn driver_mic() -> Snapshot {
        Snapshot {
            id: 30,
            uid: CHAT_MIC_DRIVER_UID.into(),
            name: "Chat Mic (GoXLR)".into(),
            sub_devices: vec![],
            output_pair: None,
            input_pair: Some((1, 2)),
            ..Snapshot::default()
        }
    }

    #[test]
    fn the_driver_mic_is_the_chat_mic_when_it_is_there() {
        let snapshots = [goxlr(), driver_mic()];
        assert_eq!(
            state_of(spec("Chat Mic"), Some(GOXLR_UID), &snapshots),
            DeviceState::Ok
        );
        assert_eq!(
            state_of(spec("Chat Mic"), None, &snapshots),
            DeviceState::Offline
        );
        // Only the Chat Mic: every other split device is still an aggregate.
        assert_eq!(
            state_of(spec("Sampler"), Some(GOXLR_UID), &snapshots),
            DeviceState::Missing
        );
    }

    #[test]
    fn with_the_driver_the_default_input_is_its_mic_not_the_aggregate() {
        let mut system = split("System", GOXLR_UID, (1, 2), (1, 2));
        system.id = 21;
        let mut aggregate = split("Chat Mic", GOXLR_UID, (1, 2), (3, 4));
        aggregate.id = 22;
        let snapshots = [goxlr(), system, aggregate, driver_mic()];

        let on_driver = DefaultIds {
            output: Some(21),
            input: Some(30),
        };
        assert!(status_from(&snapshots, on_driver).defaults_are_ours);
        let on_aggregate = DefaultIds {
            output: Some(21),
            input: Some(22),
        };
        assert!(!status_from(&snapshots, on_aggregate).defaults_are_ours);
    }

    #[test]
    fn status_lists_all_eight_in_order() {
        let status = status_from(&[goxlr()], DefaultIds::default());
        assert_eq!(status.goxlr.as_deref(), Some("GoXLR"));
        let labels: Vec<_> = status.devices.iter().map(|d| d.label).collect();
        assert_eq!(
            labels,
            [
                "System",
                "Game",
                "Chat",
                "Music",
                "Sample",
                "Stream Mix",
                "Chat Mic",
                "Sampler"
            ]
        );
        assert!(status
            .devices
            .iter()
            .all(|d| d.state == DeviceState::Missing));
    }
}
