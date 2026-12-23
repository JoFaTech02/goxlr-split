//! What the Mac plays and listens through while the GoXLR is unplugged.
//!
//! The split devices and the Chat Mic driver stay on the Mac without the GoXLR, so macOS
//! sees no reason to move its defaults off them: apps would play to nothing and hear
//! silence. So the app moves them, and moves them back when the GoXLR returns.

use serde::{Deserialize, Serialize};

use crate::coreaudio::{self, DeviceId, Direction, Snapshot};
use crate::split;

/// One direction's default device. Both are device UIDs, which survive a restart.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Side {
    /// What the Mac used before GoXLR Split's devices became the default.
    pub before: Option<String>,
    /// The device filling in until the GoXLR is back. If the default is another one by
    /// then, the user picked it, and it stays.
    pub standing_in: Option<String>,
    /// Whether the default was one of GoXLR Split's devices when the GoXLR was last here.
    pub on_goxlr: bool,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Memory {
    pub output: Side,
    pub input: Side,
}

impl Memory {
    fn side_mut(&mut self, direction: Direction) -> &mut Side {
        match direction {
            Direction::Output => &mut self.output,
            Direction::Input => &mut self.input,
        }
    }
}

const DIRECTIONS: [Direction; 2] = [Direction::Output, Direction::Input];

/// The Mac's own device for this direction: the one it used before, else its built-in one,
/// else any other real one. Never a virtual device nobody chose.
fn pick<'a>(
    direction: Direction,
    before: Option<&str>,
    snapshots: &'a [Snapshot],
) -> Option<&'a Snapshot> {
    let usable = || {
        snapshots
            .iter()
            .filter(move |s| s.has(direction) && !split::needs_goxlr(s))
    };
    usable()
        .find(|s| Some(s.uid.as_str()) == before)
        .or_else(|| usable().find(|s| s.is_built_in()))
        .or_else(|| usable().find(|s| s.is_physical()))
}

/// Which device to make the default now, if any. Updates `side` to match.
fn step(
    direction: Direction,
    side: &mut Side,
    default: Option<DeviceId>,
    snapshots: &[Snapshot],
) -> Option<DeviceId> {
    let current = snapshots.iter().find(|s| Some(s.id) == default);
    if split::find_goxlr(snapshots).is_none() {
        // macOS moves off a dead device by itself, but goes back the moment it returns, before
        // the routes are ready. A device this app picked stays until the app moves it.
        let macos_moved = side.on_goxlr && side.standing_in.is_none();
        if current.is_some_and(|s| !split::needs_goxlr(s)) && !macos_moved {
            return None;
        }
        let device = pick(direction, side.before.as_deref(), snapshots)?;
        side.on_goxlr = false;
        side.standing_in = Some(device.uid.clone());
        return Some(device.id);
    }

    side.on_goxlr = current.is_some_and(split::needs_goxlr);
    let standing_in = side.standing_in.as_deref()?;
    match current {
        Some(s) if s.uid != standing_in => {
            if !split::needs_goxlr(s) {
                side.before = Some(s.uid.clone());
            }
            side.standing_in = None;
            None
        }
        _ => {
            // Not made yet: keep the note, and try again on the next change.
            let ours = split::default_for(direction, snapshots)?;
            side.standing_in = None;
            side.on_goxlr = true;
            Some(ours.id)
        }
    }
}

/// Moves the Mac's defaults off GoXLR Split's devices while the GoXLR is gone, and back when
/// it returns. `before_return` gets the output's UID right before the sound goes back to it.
pub fn follow_goxlr(memory: &mut Memory, before_return: impl Fn(&str)) {
    let snapshots = coreaudio::snapshots();
    for direction in DIRECTIONS {
        let side = memory.side_mut(direction);
        let was = side.clone();
        let default = coreaudio::default_device(direction);
        if let Some(id) = step(direction, side, default, &snapshots) {
            let device = snapshots.iter().find(|s| s.id == id);
            if let Some(device) = device.filter(|s| split::needs_goxlr(s)) {
                if matches!(direction, Direction::Output) {
                    before_return(&device.uid);
                }
            }
            if let Err(status) = coreaudio::set_default_device(direction, id) {
                eprintln!("Could not change the Mac's default device (CoreAudio error {status})");
                *side = was;
            }
        }
    }
}

/// Notes what the Mac uses now, before GoXLR Split's devices take over.
pub fn remember(memory: &mut Memory) {
    let snapshots = coreaudio::snapshots();
    for direction in DIRECTIONS {
        let default = coreaudio::default_device(direction);
        note(memory.side_mut(direction), default, &snapshots);
    }
}

/// With the GoXLR unplugged, what the Mac uses now is also what fills in for it.
fn note(side: &mut Side, default: Option<DeviceId>, snapshots: &[Snapshot]) {
    let current = snapshots
        .iter()
        .find(|s| Some(s.id) == default && !split::needs_goxlr(s));
    if let Some(device) = current {
        side.before = Some(device.uid.clone());
        side.standing_in = split::find_goxlr(snapshots)
            .is_none()
            .then(|| device.uid.clone());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::coreaudio::{TRANSPORT_BUILT_IN, TRANSPORT_USB, TRANSPORT_VIRTUAL};

    fn mic(id: DeviceId, uid: &str, transport: u32) -> Snapshot {
        Snapshot {
            id,
            uid: uid.into(),
            name: uid.into(),
            transport,
            inputs: true,
            ..Snapshot::default()
        }
    }

    fn goxlr() -> Snapshot {
        mic(
            1,
            "AppleUSBAudioEngine:TC-Helicon:GoXLR:1:1,2",
            TRANSPORT_USB,
        )
    }

    fn chat_mic() -> Snapshot {
        mic(2, split::CHAT_MIC_DRIVER_UID, TRANSPORT_VIRTUAL)
    }

    fn others() -> Vec<Snapshot> {
        vec![
            chat_mic(),
            mic(3, "call-app", TRANSPORT_VIRTUAL),
            mic(4, "usb-mic", TRANSPORT_USB),
            mic(5, "built-in", TRANSPORT_BUILT_IN),
        ]
    }

    fn connected() -> Vec<Snapshot> {
        let mut all = others();
        all.push(goxlr());
        all
    }

    fn input(side: &mut Side, default: DeviceId, snapshots: &[Snapshot]) -> Option<DeviceId> {
        step(Direction::Input, side, Some(default), snapshots)
    }

    #[test]
    fn an_unplug_goes_to_what_the_mac_used_before_and_a_plug_in_goes_back() {
        let mut side = Side {
            before: Some("usb-mic".into()),
            standing_in: None,
            ..Side::default()
        };
        assert_eq!(input(&mut side, 2, &others()), Some(4));
        assert_eq!(side.standing_in.as_deref(), Some("usb-mic"));
        assert_eq!(input(&mut side, 4, &connected()), Some(2));
        assert_eq!(side.standing_in, None);
        assert_eq!(side.before.as_deref(), Some("usb-mic"));
    }

    #[test]
    fn with_nothing_remembered_the_built_in_device_fills_in() {
        assert_eq!(input(&mut Side::default(), 2, &others()), Some(5));
    }

    #[test]
    fn a_mac_without_a_built_in_mic_gets_a_real_one_never_a_virtual_one() {
        let mut snapshots = others();
        snapshots.retain(|s| s.uid != "built-in");
        assert_eq!(input(&mut Side::default(), 2, &snapshots), Some(4));
        snapshots.retain(|s| s.uid != "usb-mic");
        assert_eq!(input(&mut Side::default(), 2, &snapshots), None);
    }

    #[test]
    fn a_remembered_device_that_is_gone_is_not_waited_for() {
        let mut side = Side {
            before: Some("left-at-work".into()),
            standing_in: None,
            ..Side::default()
        };
        assert_eq!(input(&mut side, 2, &others()), Some(5));
    }

    #[test]
    fn a_default_macos_moved_off_the_goxlr_is_picked_again_so_it_does_not_jump_back() {
        let mut side = Side::default();
        assert_eq!(input(&mut side, 2, &connected()), None);
        assert_eq!(input(&mut side, 4, &others()), Some(5));
        assert_eq!(side.standing_in.as_deref(), Some("built-in"));
        assert_eq!(input(&mut side, 5, &others()), None);
        assert_eq!(input(&mut side, 5, &connected()), Some(2));
    }

    #[test]
    fn a_dead_goxlr_still_on_the_list_does_not_make_macos_move_look_like_a_choice() {
        let mut side = Side::default();
        assert_eq!(input(&mut side, 2, &connected()), None);
        let mut leaving = connected();
        leaving.last_mut().expect("the GoXLR").dead = true;
        assert_eq!(input(&mut side, 4, &leaving), Some(5));
        assert_eq!(side.standing_in.as_deref(), Some("built-in"));
    }

    #[test]
    fn a_device_picked_before_the_unplug_stays() {
        let mut side = Side::default();
        assert_eq!(input(&mut side, 2, &connected()), None);
        assert_eq!(input(&mut side, 4, &connected()), None);
        assert_eq!(input(&mut side, 4, &others()), None);
        assert_eq!(input(&mut side, 4, &connected()), None);
    }

    #[test]
    fn another_default_is_left_alone_while_unplugged() {
        let mut side = Side::default();
        assert_eq!(input(&mut side, 4, &others()), None);
        assert_eq!(side, Side::default());
    }

    #[test]
    fn a_device_picked_while_unplugged_stays_and_is_remembered() {
        let mut side = Side {
            before: None,
            standing_in: Some("built-in".into()),
            ..Side::default()
        };
        assert_eq!(input(&mut side, 4, &connected()), None);
        assert_eq!(side.before.as_deref(), Some("usb-mic"));
        assert_eq!(side.standing_in, None);
    }

    #[test]
    fn a_connected_goxlr_changes_nothing_by_itself() {
        assert_eq!(input(&mut Side::default(), 4, &connected()), None);
        assert_eq!(input(&mut Side::default(), 2, &connected()), None);
    }

    #[test]
    fn it_waits_for_the_chat_mic_to_exist_before_going_back() {
        let mut side = Side {
            before: None,
            standing_in: Some("built-in".into()),
            ..Side::default()
        };
        let mut snapshots = connected();
        snapshots.retain(|s| s.uid != split::CHAT_MIC_DRIVER_UID);
        assert_eq!(input(&mut side, 5, &snapshots), None);
        assert_eq!(side.standing_in.as_deref(), Some("built-in"));
    }

    #[test]
    fn turned_on_while_unplugged_it_takes_over_at_the_next_plug_in() {
        let mut side = Side::default();
        note(&mut side, Some(4), &others());
        assert_eq!(input(&mut side, 4, &connected()), Some(2));
    }
}
