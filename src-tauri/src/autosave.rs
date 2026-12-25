//! Saves the Utility's profile shortly after a fader or a mute has changed. The Utility loads the
//! profile as it was last saved when the GoXLR is plugged in, so without this a volume turned down
//! since then comes back up.
//!
//! The Utility sends something over its live connection for every change. What it says does not
//! matter here: once it has gone quiet, one look at the desk tells what is new. In between, the
//! thread is blocked and costs nothing.

use std::io::{BufRead, BufReader, ErrorKind, Read, Write};
use std::net::TcpStream;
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

/// The part of the desk that is watched, for one profile.
#[derive(Debug, Clone, PartialEq)]
struct Levels {
    profile: String,
    /// Channel, volume and mute, by fader.
    faders: Vec<(String, u8, String)>,
}

impl Levels {
    fn of(desk: &Desk) -> Self {
        Self {
            profile: desk.profile.clone(),
            faders: desk
                .faders
                .iter()
                .map(|f| (f.channel.clone(), f.volume, f.mute_state.clone()))
                .collect(),
        }
    }

    /// A profile that was just loaded has nothing to save, however different it is. The motors
    /// may stop a step or two off, and saving that each time would let the volume creep.
    fn changed_since(&self, before: Option<&Levels>) -> bool {
        before.is_some_and(|before| before.profile == self.profile && before != self)
    }
}

/// Runs for as long as the app does.
pub fn start() {
    std::thread::spawn(|| loop {
        if let Some(stream) = listen() {
            follow(stream);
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
    let mut known = None;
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
                known = look(known);
            }
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(_) => return,
        }
    }
}

/// Saves what is new since `known`, and returns what is known now.
fn look(known: Option<Levels>) -> Option<Levels> {
    // Both load or move everything and put it back. The first look after that starts over, as the
    // motors may come to rest a step off.
    if show::is_running() || sleep::is_asleep() {
        return None;
    }
    let desk = utility::desk().ok()?;
    let now = Levels::of(&desk);
    if desk.profile != sleep::SLEEP_PROFILE && now.changed_since(known.as_ref()) {
        if let Err(e) = Connection::open(&desk.serial).and_then(|mut c| c.save_profile()) {
            eprintln!("{e}");
            // Still unsaved, so the next change tries again.
            return known;
        }
    }
    Some(now)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn levels(profile: &str, music: u8, mute: &str) -> Levels {
        Levels {
            profile: profile.to_string(),
            faders: vec![("Music".to_string(), music, mute.to_string())],
        }
    }

    #[test]
    fn a_moved_fader_or_a_mute_is_saved() {
        let before = levels("Streaming", 165, "Unmuted");
        assert!(levels("Streaming", 124, "Unmuted").changed_since(Some(&before)));
        assert!(levels("Streaming", 165, "MutedToAll").changed_since(Some(&before)));
        assert!(!before.changed_since(Some(&before)));
    }

    #[test]
    fn a_profile_that_was_just_loaded_is_not_saved() {
        let loaded = levels("Streaming", 164, "Unmuted");
        assert!(!loaded.changed_since(None));
        assert!(!loaded.changed_since(Some(&levels("Sleep", 0, "Unmuted"))));
    }
}
