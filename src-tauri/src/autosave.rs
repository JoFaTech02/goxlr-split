//! Saves the Utility's profile shortly after a fader or a mute has changed. The Utility loads the
//! profile as it was last saved when the GoXLR is plugged in, so without this a volume turned down
//! since then comes back up.
//!
//! The Utility sends something over its live connection for every change. What it says does not
//! matter here: once it has gone quiet, one look at the desk tells what is new. In between, the
//! thread is blocked and costs nothing.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use crate::utility::{self, Connection, Desk};
use crate::{show, sleep};

/// How long it has to be quiet before a change is saved. Long enough for a fader to come to rest,
/// short enough to be done before somebody reaches for the cable.
const QUIET: Duration = Duration::from_secs(1);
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
    // The first look is due without a change: it is what later ones are held against.
    let mut due = true;
    let mut chunk = [0u8; 4096];
    loop {
        let wait = due.then_some(QUIET);
        if stream.get_ref().set_read_timeout(wait).is_err() {
            return;
        }
        match stream.read(&mut chunk) {
            Ok(0) => return,
            Ok(_) => due = true,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                due = false;
                look();
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

/// Saves the profile if a fader or a mute is new.
fn look() {
    // Both load or move everything and put it back. The first look after that starts over, as the
    // motors may come to rest a step off.
    if show::is_running() || sleep::is_asleep() {
        *saved() = None;
        return;
    }
    let Ok(desk) = utility::desk() else {
        *saved() = None;
        return;
    };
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
}
