//! The fader show: waves of full glides across the motorised faders, with a colour sweep.
//!
//! It runs muted. "Mute to all" on a full-size GoXLR glides the fader to zero,
//! silences the channel and remembers where the fader was; unmuting glides it
//! back. So the wave moves real faders without moving any sound, and the desk's
//! own firmware does the return. Lighting is reloaded from the saved profile.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::utility::{self, Connection, Desk, UtilityError, MUTED_TO_ALL, UNMUTED};

/// How often the lights are repainted and the timeline is checked.
const FRAME: Duration = Duration::from_millis(70);
/// A motor fader is smooth when it is given one target and left to glide there:
/// that is the firmware's own movement, the one seen on mute and on profile load.
/// Feeding it a stream of small targets makes it start and stop, which looks like
/// hacking. So every move here is a full glide, and no fader is given a new target
/// until this long after its last one.
const GLIDE: Duration = Duration::from_millis(900);
/// The next fader sets off this long after its neighbour, which is what makes a wave.
const STAGGER_MS: u64 = 170;
/// Top of a sweep on the Utility's 0 to 255 scale. Short of the end stop.
const HIGH: u8 = 228;
const MID: u8 = 120;
const FADERS: usize = 4;
const HUE_SPREAD: f64 = 0.16;
const HUE_SPEED: f64 = 0.22;
/// A returned fader may sit this far from where it was and still count as back.
const RETURN_TOLERANCE: i32 = 6;

/// One glide: at `at_ms`, fader `fader` is sent to `target`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Move {
    pub at_ms: u64,
    pub fader: usize,
    pub target: u8,
}

/// The choreography. Each step sends every fader to one target, left to right or
/// right to left, a stagger apart; the next step waits for the last glide to land.
pub fn timeline() -> Vec<Move> {
    // (targets for faders A to D, right_to_left)
    let steps: [([u8; FADERS], bool); 8] = [
        ([HIGH; FADERS], false),
        ([0; FADERS], false),
        ([HIGH; FADERS], true),
        ([0; FADERS], true),
        ([HIGH, 0, HIGH, 0], false),
        ([0, HIGH, 0, HIGH], false),
        ([MID, HIGH, HIGH, MID], true),
        ([0; FADERS], false),
    ];
    let step_ms = GLIDE.as_millis() as u64 + STAGGER_MS * (FADERS as u64 - 1);
    let mut moves = Vec::new();
    // Where each fader rests. Muted faders start at the bottom.
    let mut resting = [0u8; FADERS];
    for (index, (targets, right_to_left)) in steps.iter().enumerate() {
        for order in 0..FADERS {
            let fader = if *right_to_left {
                FADERS - 1 - order
            } else {
                order
            };
            // A fader already where the step wants it has nothing to do.
            if resting[fader] != targets[fader] {
                moves.push(Move {
                    at_ms: index as u64 * step_ms + order as u64 * STAGGER_MS,
                    fader,
                    target: targets[fader],
                });
                resting[fader] = targets[fader];
            }
        }
    }
    moves
}

pub fn duration() -> Duration {
    let last = timeline().iter().map(|m| m.at_ms).max().unwrap_or(0);
    Duration::from_millis(last) + GLIDE
}

static RUNNING: AtomicBool = AtomicBool::new(false);

pub fn is_running() -> bool {
    RUNNING.load(Ordering::SeqCst)
}

/// Blocks for the length of the show. Returns straight away if one is already running.
pub fn run() -> Result<(), UtilityError> {
    // Its end puts the colours and faders back, which would wake a sleeping desk.
    if crate::sleep::is_asleep() {
        return Err(UtilityError::Asleep);
    }
    if RUNNING.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    let result = utility::desk().and_then(|desk| {
        let mut connection = Connection::open(&desk.serial)?;
        let played = mute_all(&mut connection, &desk).and_then(|()| play(&mut connection, &desk));
        // Put everything back even when a frame failed half way. A fresh
        // connection, in case the failure was the old one dying.
        let restored = Connection::open(&desk.serial).and_then(|mut c| restore(&mut c, &desk));
        played.and(restored)
    });
    RUNNING.store(false, Ordering::SeqCst);
    result
}

fn mute_all(connection: &mut Connection, desk: &Desk) -> Result<(), UtilityError> {
    for fader in &desk.faders {
        connection.set_fader_mute(&fader.letter, MUTED_TO_ALL)?;
    }
    std::thread::sleep(GLIDE);
    Ok(())
}

fn play(connection: &mut Connection, desk: &Desk) -> Result<(), UtilityError> {
    let mut pending = timeline().into_iter().peekable();
    let total = duration();
    let start = Instant::now();
    let mut frame = 0usize;
    while start.elapsed() < total {
        let frame_start = Instant::now();
        let now_ms = start.elapsed().as_millis() as u64;
        while let Some(next) = pending.next_if(|m| m.at_ms <= now_ms) {
            if let Some(fader) = desk.faders.get(next.fader) {
                connection.set_volume_raw(&fader.channel, next.target)?;
            }
        }
        // One fader's colours per frame: the sweep stays fluid, and lights do not touch the motors.
        let lit = frame % desk.faders.len().max(1);
        if let Some(fader) = desk.faders.get(lit) {
            let (top, bottom) = colours(start.elapsed().as_secs_f64(), lit);
            connection.set_fader_colours(&fader.letter, &top, &bottom)?;
        }
        frame += 1;
        std::thread::sleep(FRAME.saturating_sub(frame_start.elapsed()));
    }
    Ok(())
}

fn restore(connection: &mut Connection, desk: &Desk) -> Result<(), UtilityError> {
    let mut result = connection.load_profile_colours(&desk.profile);
    for fader in &desk.faders {
        // Colours edited but not yet saved would be lost to the reload alone.
        let colours =
            connection.set_fader_colours(&fader.letter, &fader.colour_top, &fader.colour_bottom);
        let mute = connection.set_fader_mute(&fader.letter, &fader.mute_state);
        result = result.and(colours).and(mute);
    }
    std::thread::sleep(GLIDE);

    // Trust, then check: a fader that did not make it home is sent there.
    if let Ok(now) = utility::desk() {
        for fader in desk.faders.iter().filter(|f| f.mute_state == UNMUTED) {
            let arrived = now
                .faders
                .iter()
                .find(|f| f.letter == fader.letter)
                .is_some_and(|f| {
                    (i32::from(f.volume) - i32::from(fader.volume)).abs() <= RETURN_TOLERANCE
                });
            if !arrived {
                result = result.and(connection.set_volume_raw(&fader.channel, fader.volume));
            }
        }
    }
    result
}

/// A rainbow that travels across the faders, top and bottom a little apart.
pub fn colours(t: f64, index: usize) -> (String, String) {
    let hue = t * HUE_SPEED + index as f64 * HUE_SPREAD;
    (hex(hue), hex(hue + HUE_SPREAD))
}

/// Full-brightness colour for a hue in turns, as the RRGGBB the Utility takes.
fn hex(hue: f64) -> String {
    let h = hue.rem_euclid(1.0) * 6.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    let byte = |v: f64| (v * 255.0).round() as u8;
    format!("{:02X}{:02X}{:02X}", byte(r), byte(g), byte(b))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_fader_is_retargeted_before_its_glide_can_finish() {
        let moves = timeline();
        for fader in 0..FADERS {
            let times: Vec<u64> = moves
                .iter()
                .filter(|m| m.fader == fader)
                .map(|m| m.at_ms)
                .collect();
            for pair in times.windows(2) {
                assert!(
                    pair[1] - pair[0] >= GLIDE.as_millis() as u64,
                    "fader {fader} retargeted after {} ms",
                    pair[1] - pair[0]
                );
            }
        }
    }

    #[test]
    fn every_fader_ends_at_the_bottom_where_mute_left_it() {
        let moves = timeline();
        for fader in 0..FADERS {
            let last = moves.iter().rfind(|m| m.fader == fader).unwrap();
            assert_eq!(last.target, 0, "fader {fader}");
        }
    }

    #[test]
    fn neighbours_set_off_a_stagger_apart_so_it_reads_as_a_wave() {
        let moves = timeline();
        let first: Vec<&Move> = moves.iter().take(FADERS).collect();
        assert_eq!(
            first.iter().map(|m| m.fader).collect::<Vec<_>>(),
            [0, 1, 2, 3]
        );
        assert_eq!(first[1].at_ms - first[0].at_ms, STAGGER_MS);
        // The third step runs the other way.
        let third: Vec<usize> = moves
            .iter()
            .filter(|m| m.at_ms >= 2 * 1410)
            .take(FADERS)
            .map(|m| m.fader)
            .collect();
        assert_eq!(third, [3, 2, 1, 0]);
    }

    #[test]
    fn a_fader_already_in_place_is_left_alone() {
        // Step 5 to step 6 swaps every fader, step 7 leaves B and C at the top.
        let moves = timeline();
        let last_step_start = 6 * 1410;
        let movers: Vec<usize> = moves
            .iter()
            .filter(|m| m.at_ms >= last_step_start && m.at_ms < last_step_start + 1410)
            .map(|m| m.fader)
            .collect();
        assert!(!movers.contains(&1), "B was already at the top");
        assert!(movers.contains(&0) && movers.contains(&3));
    }

    #[test]
    fn targets_stay_off_the_top_end_stop() {
        assert!(timeline().iter().all(|m| m.target <= HIGH));
    }

    #[test]
    fn the_whole_show_is_about_twelve_seconds() {
        let seconds = duration().as_secs_f64();
        assert!((10.0..=13.0).contains(&seconds), "{seconds}");
    }

    #[test]
    fn hues_are_the_primaries_where_they_should_be() {
        assert_eq!(hex(0.0), "FF0000");
        assert_eq!(hex(1.0 / 3.0), "00FF00");
        assert_eq!(hex(2.0 / 3.0), "0000FF");
        assert_eq!(hex(1.0), "FF0000");
    }
}
