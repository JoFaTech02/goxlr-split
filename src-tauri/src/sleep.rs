//! Puts the desk to sleep: the colours of the user's own Sleep profile, every fader down and the
//! voice effect knobs at 0. The faders go down by volume, not by mute, because a fader muted to
//! all blinks. Waking loads the profile as it is saved. Sleep itself is never saved into it.

use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::show;
use crate::utility::{self, Connection, Desk, UtilityError, EFFECT_KNOBS};

/// The Utility profile whose colours mean "dark". TC-Helicon ships one by this name.
pub const SLEEP_PROFILE: &str = "Sleep";

/// How long the faders take to come down. One jump to 0 runs every motor at full speed into the
/// bottom, which slams; a target moved every frame lets them glide and land softly.
const SINK: Duration = Duration::from_millis(1200);
/// Fast enough that the next target arrives before a motor stops: steps 100 ms apart stuttered.
const SINK_FRAME: Duration = Duration::from_millis(20);

/// The desk as it was when it went to sleep. None while it is awake.
static ASLEEP: Mutex<Option<Desk>> = Mutex::new(None);

pub fn is_asleep() -> bool {
    ASLEEP.lock().is_ok_and(|asleep| asleep.is_some())
}

pub fn can_sleep(desk: &Desk) -> bool {
    desk.profiles.iter().any(|p| p == SLEEP_PROFILE)
}

pub fn sleep() -> Result<(), UtilityError> {
    // The show puts everything back at its end, which would wake the desk.
    if show::is_running() {
        return Err(UtilityError::ShowRunning);
    }
    let desk = utility::desk()?;
    if !can_sleep(&desk) {
        return Err(UtilityError::NoSleepProfile);
    }
    {
        let mut asleep = ASLEEP.lock().map_err(|_| UtilityError::NotRunning)?;
        if asleep.is_some() {
            return Ok(());
        }
        // Set before the first command, so a failure half way can still be woken from. The lock
        // is not held through the glides: the menu reads it on the main thread.
        *asleep = Some(desk.clone());
    }
    let mut connection = Connection::open(&desk.serial)?;
    // The lights go first, as waking changes them together with the faders. Then every fader
    // glides down at once, slowing near the bottom.
    connection.load_profile_colours(SLEEP_PROFILE)?;
    let start = Instant::now();
    loop {
        let frame = Instant::now();
        let progress = start.elapsed().as_secs_f64() / SINK.as_secs_f64();
        for fader in &desk.faders {
            connection.set_volume_raw(&fader.channel, sunk(fader.volume, progress))?;
        }
        if progress >= 1.0 {
            break;
        }
        std::thread::sleep(SINK_FRAME.saturating_sub(frame.elapsed()));
    }
    for knob in EFFECT_KNOBS {
        connection.set_effect_amount(knob, 0)?;
    }
    Ok(())
}

/// Where a fader that started at `from` stands at `progress` (0 to 1) of the way down. Eases out,
/// so it slows near the bottom, and is exactly 0 from 1 on.
fn sunk(from: u8, progress: f64) -> u8 {
    let left = 1.0 - progress.clamp(0.0, 1.0);
    (f64::from(from) * left * left).round() as u8
}

pub fn wake() -> Result<(), UtilityError> {
    let Some(before) = ASLEEP.lock().map_err(|_| UtilityError::NotRunning)?.clone() else {
        return Ok(());
    };
    // The profile as saved, as if picked in the Utility: colours, faders and knobs all come
    // from it. False: it is already the Utility's chosen profile, nothing to remember.
    Connection::open(&before.serial)?.load_profile(&before.profile)?;
    if let Ok(mut asleep) = ASLEEP.lock() {
        *asleep = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn desk_with(profiles: &[&str]) -> Desk {
        Desk {
            serial: "S1".to_string(),
            profile: "JoFaTech".to_string(),
            faders: Vec::new(),
            chat_mic: Vec::new(),
            profiles: profiles.iter().map(|p| p.to_string()).collect(),
        }
    }

    #[test]
    fn faders_slow_down_and_end_at_exactly_zero() {
        let path: Vec<u8> = (0..=60).map(|i| sunk(255, f64::from(i) / 60.0)).collect();
        assert_eq!(path[0], 255);
        assert!(path.windows(2).all(|w| w[1] <= w[0]));
        // The last stretch moves less than the first: it lands softly.
        assert!(path[50] - path[60] < path[0] - path[10]);
        assert_eq!(sunk(200, 1.4), 0);
    }

    #[test]
    fn the_desk_sleeps_only_with_a_profile_named_sleep() {
        assert!(can_sleep(&desk_with(&["JoFaTech", "Sleep"])));
        assert!(!can_sleep(&desk_with(&["JoFaTech", "Sleepy", "sleep"])));
    }
}
