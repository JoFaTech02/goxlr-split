//! Puts the desk to sleep: the colours of the user's own Sleep profile, every fader down and the
//! voice effect knobs at 0. The faders go down by volume, not by mute, because a fader muted to
//! all blinks. Waking loads the profile as it is saved. Sleep itself is never saved into it.

use std::sync::Mutex;
use std::time::Duration;

use crate::show;
use crate::utility::{self, Connection, Desk, UtilityError, EFFECT_KNOBS};

/// The Utility profile whose colours mean "dark". TC-Helicon ships one by this name.
pub const SLEEP_PROFILE: &str = "Sleep";
/// The faders sink together in this many small steps, like a desk powering down. One jump to 0
/// sends every motor at full speed at once, which looked abrupt.
const SINK_STEPS: u32 = 15;
/// Between two steps: 15 of them take 1.5 s.
const SINK_STEP: Duration = Duration::from_millis(100);
/// For the motors to settle after the last step, before the lights go.
const SETTLE: Duration = Duration::from_millis(300);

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
    // All faders together, a little lower each step, then the lights once they have landed.
    for step in 1..=SINK_STEPS {
        for fader in &desk.faders {
            connection.set_volume_raw(&fader.channel, sunk(fader.volume, step, SINK_STEPS))?;
        }
        std::thread::sleep(SINK_STEP);
    }
    std::thread::sleep(SETTLE);
    for knob in EFFECT_KNOBS {
        connection.set_effect_amount(knob, 0)?;
    }
    connection.load_profile_colours(SLEEP_PROFILE)
}

/// Where a fader that started at `from` stands after `step` of `steps`. Eases out, so the faders
/// slow down as they reach the bottom, and ends at exactly 0.
fn sunk(from: u8, step: u32, steps: u32) -> u8 {
    let left = 1.0 - f64::from(step.min(steps)) / f64::from(steps.max(1));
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
    fn faders_sink_steadily_to_exactly_zero() {
        let path: Vec<u8> = (1..=SINK_STEPS).map(|step| sunk(255, step, SINK_STEPS)).collect();
        assert!(path[0] < 255);
        assert!(path.windows(2).all(|w| w[1] <= w[0]));
        assert_eq!(path.last(), Some(&0));
        assert_eq!(sunk(0, 3, SINK_STEPS), 0);
    }

    #[test]
    fn the_desk_sleeps_only_with_a_profile_named_sleep() {
        assert!(can_sleep(&desk_with(&["JoFaTech", "Sleep"])));
        assert!(!can_sleep(&desk_with(&["JoFaTech", "Sleepy", "sleep"])));
    }
}
