//! Saves the Utility's profile shortly after a fader or a mute has changed. The Utility loads the
//! profile as it was last saved when the GoXLR is plugged in, so without this a volume turned down
//! since then comes back up.
//!
//! The Utility sends something over its live connection for every change. What it says does not
//! matter here: once it has gone quiet, one look at the desk tells what is new. In between, the
//! thread is blocked and costs nothing.
//!
//! A cable pulled before it went quiet leaves nothing to save. So the desk is also glanced at while
//! something moves, and what was lost that way is put back when the GoXLR returns.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use crate::utility::{self, Connection, Desk, UtilityError, UNMUTED};
use crate::{show, sleep};

/// How long it has to be quiet before a change is saved. Long enough for a fader to come to rest,
/// short enough to be done before somebody reaches for the cable.
const QUIET: Duration = Duration::from_secs(1);
/// How often the desk is glanced at while something moves.
const GLANCE: Duration = Duration::from_millis(50);
/// How far off, of 255, the motors may stop after a profile has been loaded.
const DRIFT: u8 = 6;
/// While the Utility is closed.
const RETRY: Duration = Duration::from_secs(10);
/// The key is the protocol's own example. It only guards against caches, and there are none here.
const LISTEN_REQUEST: &[u8] = b"GET /api/websocket HTTP/1.1\r\nHost: localhost\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Key: dGhlIHNhbXBsZSBub25jZQ==\r\nSec-WebSocket-Version: 13\r\n\r\n";
const LISTENING: &str = "HTTP/1.1 101";

/// The desk as it was when its profile was last loaded or saved. None while that is not known.
static SAVED: Mutex<Option<Desk>> = Mutex::new(None);

/// Whether the profile on disk is behind the desk. Also when that is not known.
pub fn has_unsaved(desk: &Desk) -> bool {
    differs(&saved(), desk)
}

fn differs(saved: &Option<Desk>, desk: &Desk) -> bool {
    saved
        .as_ref()
        .is_none_or(|saved| saved.profile != desk.profile || saved.everything != desk.everything)
}

fn saved() -> MutexGuard<'static, Option<Desk>> {
    SAVED.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Whether a fader or a mute is new since `saved`. A profile that was just loaded has nothing to
/// save, however different it is. The motors may stop a step or two off, and saving that each time
/// would let the volume creep.
fn moved_since(saved: &Desk, desk: &Desk) -> bool {
    let levels = |desk: &Desk| -> Vec<(String, u8, String)> {
        desk.faders
            .iter()
            .map(|f| (f.channel.clone(), f.volume, f.mute_state.clone()))
            .collect()
    };
    saved.profile == desk.profile && levels(saved) != levels(desk)
}

/// A fader or a mute that changed right before the GoXLR was unplugged.
#[derive(Debug, Clone, PartialEq)]
enum Change {
    Mute { fader: String, state: String },
    Volume { channel: String, volume: u8 },
}

/// The desk as it was unplugged, with changes that never reached the profile.
struct Lost {
    saved: Desk,
    seen: Desk,
}

impl Lost {
    /// What to put back on `desk`, which has just loaded the profile as it was saved. A fader that
    /// has been moved again since is left where it is.
    fn changes(&self, desk: &Desk) -> Vec<Change> {
        let mut changes = Vec::new();
        if desk.serial != self.saved.serial || desk.profile != self.saved.profile {
            return changes;
        }
        for seen in &self.seen.faders {
            let same = |desk: &Desk| {
                desk.faders
                    .iter()
                    .find(|f| f.letter == seen.letter && f.channel == seen.channel)
                    .cloned()
            };
            let (Some(saved), Some(now)) = (same(&self.saved), same(desk)) else {
                continue;
            };
            if now.mute_state != saved.mute_state || now.volume.abs_diff(saved.volume) > DRIFT {
                continue;
            }
            if seen.mute_state != saved.mute_state {
                changes.push(Change::Mute {
                    fader: seen.letter.clone(),
                    state: seen.mute_state.clone(),
                });
            }
            // A muted fader stands at 0, which is not its volume.
            if seen.mute_state == UNMUTED && seen.volume != saved.volume {
                changes.push(Change::Volume {
                    channel: seen.channel.clone(),
                    volume: seen.volume,
                });
            }
        }
        changes
    }

    /// The Utility tells of these like of any other change, so they are saved by the next look.
    fn put_back(&self, desk: &Desk) -> Result<(), UtilityError> {
        let changes = self.changes(desk);
        if changes.is_empty() {
            return Ok(());
        }
        let mut connection = Connection::open(&desk.serial)?;
        for change in changes {
            match change {
                Change::Mute { fader, state } => connection.set_fader_mute(&fader, &state)?,
                Change::Volume { channel, volume } => {
                    connection.set_volume_raw(&channel, volume)?
                }
            }
        }
        Ok(())
    }
}

/// What is known of changes that are not in the profile yet.
#[derive(Default)]
struct Unsaved {
    /// The desk at the last glance, if a fader or a mute was new.
    seen: Option<Desk>,
    lost: Option<Lost>,
}

/// Runs for as long as the app does.
pub fn start() {
    std::thread::spawn(|| loop {
        if let Some(stream) = listen() {
            follow(stream);
            *saved() = None;
        }
        std::thread::sleep(RETRY);
    });
}

fn listen() -> Option<BufReader<TcpStream>> {
    let mut stream = BufReader::new(utility::connect()?);
    stream.get_mut().write_all(LISTEN_REQUEST).ok()?;
    let mut status = String::new();
    stream.read_line(&mut status).ok()?;
    if !status.starts_with(LISTENING) {
        return None;
    }
    loop {
        let mut header = String::new();
        if stream.read_line(&mut header).ok()? == 0 {
            return None;
        }
        if header.trim_end().is_empty() {
            return Some(stream);
        }
    }
}

/// Returns when the Utility closes the connection.
fn follow(mut stream: BufReader<TcpStream>) {
    let mut unsaved = Unsaved::default();
    // The first look is due without a change: it is what later ones are held against.
    let mut look_due = true;
    let mut glance_due = false;
    let mut glanced = Instant::now();
    let mut chunk = [0u8; 4096];
    loop {
        let wait = if glance_due {
            Some(GLANCE)
        } else {
            look_due.then_some(QUIET)
        };
        if stream.get_ref().set_read_timeout(wait).is_err() {
            return;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(_) => {
                look_due = true;
                // Also after this glance, for where the fader came to rest.
                glance_due = true;
                if glanced.elapsed() >= GLANCE {
                    unsaved.glance();
                    glanced = Instant::now();
                }
            }
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                if glance_due {
                    glance_due = false;
                    unsaved.glance();
                    glanced = Instant::now();
                } else {
                    look_due = false;
                    unsaved.look();
                }
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

impl Unsaved {
    /// Remembers a change that is too fresh to save, in case the GoXLR is unplugged before it is.
    fn glance(&mut self) {
        if show::is_running() || sleep::is_asleep() {
            *self = Self::default();
            return;
        }
        match utility::desk() {
            Ok(desk) => {
                let new = desk.profile != sleep::SLEEP_PROFILE
                    && saved()
                        .as_ref()
                        .is_some_and(|saved| moved_since(saved, &desk));
                self.seen = new.then_some(desk);
            }
            // A Utility that did not answer in time says nothing about the GoXLR.
            Err(_) if utility::is_unplugged() => {
                if let (Some(seen), Some(saved)) = (self.seen.take(), saved().clone()) {
                    self.lost = Some(Lost { saved, seen });
                }
            }
            Err(_) => {}
        }
    }

    /// Saves the profile if a fader or a mute is new.
    fn look(&mut self) {
        // Both load or move everything and put it back. The first look after that starts over, as
        // the motors may come to rest a step off.
        if show::is_running() || sleep::is_asleep() {
            *self = Self::default();
            *saved() = None;
            return;
        }
        let Ok(desk) = utility::desk() else {
            *saved() = None;
            return;
        };
        if let Some(lost) = self.lost.take() {
            if let Err(e) = lost.put_back(&desk) {
                eprintln!("{e}");
            }
            *saved() = Some(desk);
            return;
        }
        let before = saved().clone();
        if let Some(before) = before.filter(|before| before.profile == desk.profile) {
            // Anything else that is new stays unsaved, and Sleep has to know that.
            if desk.profile == sleep::SLEEP_PROFILE || !moved_since(&before, &desk) {
                return;
            }
            if let Err(e) = Connection::open(&desk.serial).and_then(|mut c| c.save_profile()) {
                eprintln!("{e}");
                // Still unsaved, so the next change tries again.
                return;
            }
        }
        *saved() = Some(desk);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utility::FaderState;
    use serde_json::json;

    fn desk(profile: &str, music: u8, mute: &str, colour: &str) -> Desk {
        Desk {
            serial: "S1".to_string(),
            profile: profile.to_string(),
            faders: vec![FaderState {
                letter: "B".to_string(),
                channel: "Music".to_string(),
                volume: music,
                colour_top: colour.to_string(),
                colour_bottom: colour.to_string(),
                mute_state: mute.to_string(),
            }],
            chat_mic: Vec::new(),
            profiles: Vec::new(),
            everything: json!({ "music": music, "mute": mute, "colour": colour }),
        }
    }

    #[test]
    fn a_moved_fader_or_a_mute_is_saved() {
        let before = desk("Streaming", 165, "Unmuted", "FFFFFF");
        assert!(moved_since(
            &before,
            &desk("Streaming", 124, "Unmuted", "FFFFFF")
        ));
        assert!(moved_since(
            &before,
            &desk("Streaming", 165, "MutedToAll", "FFFFFF")
        ));
        assert!(!moved_since(&before, &before));
    }

    #[test]
    fn a_profile_that_was_just_loaded_is_not_saved() {
        let loaded = desk("Streaming", 164, "Unmuted", "FFFFFF");
        assert!(!moved_since(
            &desk("Sleep", 0, "Unmuted", "000000"),
            &loaded
        ));
    }

    #[test]
    fn sleep_saves_only_what_is_new() {
        let saved = desk("Streaming", 165, "Unmuted", "FFFFFF");
        assert!(!differs(&Some(saved.clone()), &saved));
        // A colour does not save itself, so Sleep has to.
        let coloured = desk("Streaming", 165, "Unmuted", "00FF00");
        assert!(!moved_since(&saved, &coloured));
        assert!(differs(&Some(saved), &coloured));
        assert!(differs(&None, &coloured));
    }

    fn lost(saved: Desk, seen: Desk) -> Lost {
        Lost { saved, seen }
    }

    fn volume(volume: u8) -> Change {
        Change::Volume {
            channel: "Music".to_string(),
            volume,
        }
    }

    fn mute(state: &str) -> Change {
        Change::Mute {
            fader: "B".to_string(),
            state: state.to_string(),
        }
    }

    #[test]
    fn a_move_right_before_the_unplug_is_put_back() {
        let lost = lost(
            desk("Streaming", 84, "Unmuted", "FFFFFF"),
            desk("Streaming", 29, "Unmuted", "FFFFFF"),
        );
        // The motor stopped three steps off.
        let back = desk("Streaming", 81, "Unmuted", "FFFFFF");
        assert_eq!(lost.changes(&back), [volume(29)]);
    }

    #[test]
    fn a_mute_right_before_the_unplug_is_put_back() {
        let open = desk("Streaming", 84, "Unmuted", "FFFFFF");
        let muted = desk("Streaming", 0, "MutedToAll", "FFFFFF");
        let muting = lost(open.clone(), muted.clone());
        assert_eq!(muting.changes(&open), [mute("MutedToAll")]);
        let unmuting = lost(muted.clone(), open);
        assert_eq!(unmuting.changes(&muted), [mute("Unmuted"), volume(84)]);
    }

    #[test]
    fn what_was_changed_since_is_left_alone() {
        let lost = lost(
            desk("Streaming", 84, "Unmuted", "FFFFFF"),
            desk("Streaming", 29, "Unmuted", "FFFFFF"),
        );
        let none: [Change; 0] = [];
        let moved = desk("Streaming", 120, "Unmuted", "FFFFFF");
        assert_eq!(lost.changes(&moved), none);
        let muted = desk("Streaming", 84, "MutedToX", "FFFFFF");
        assert_eq!(lost.changes(&muted), none);
        let other_profile = desk("Evening", 84, "Unmuted", "FFFFFF");
        assert_eq!(lost.changes(&other_profile), none);
    }
}
