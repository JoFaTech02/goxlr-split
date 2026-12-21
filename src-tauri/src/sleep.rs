//! Puts the desk to sleep: the colours of the user's own Sleep profile, every fader down and the
//! voice effect knobs at 0. The faders go down by volume, not by mute, because a fader muted to
//! all blinks. Waking loads the profile as it is saved. Sleep itself is never saved into it.

use std::sync::Mutex;
use std::time::Duration;

use crate::show;
use crate::utility::{self, Connection, Desk, UtilityError, EFFECT_KNOBS};

/// The Utility profile whose colours mean "dark". TC-Helicon ships one by this name.
pub const SLEEP_PROFILE: &str = "Sleep";
/// Between one fader setting off and the next, as in the fader show's waves.
const FADER_STAGGER: Duration = Duration::from_millis(350);
/// How long a motor fader takes to glide to the bottom.
const GLIDE: Duration = Duration::from_millis(1000);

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
    // One fader after the other, then the lights once they have landed: calmer than all at once.
    for fader in &desk.faders {
        connection.set_volume_raw(&fader.channel, 0)?;
        std::thread::sleep(FADER_STAGGER);
    }
    std::thread::sleep(GLIDE);
    for knob in EFFECT_KNOBS {
        connection.set_effect_amount(knob, 0)?;
    }
    connection.load_profile_colours(SLEEP_PROFILE)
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
    fn the_desk_sleeps_only_with_a_profile_named_sleep() {
        assert!(can_sleep(&desk_with(&["JoFaTech", "Sleep"])));
        assert!(!can_sleep(&desk_with(&["JoFaTech", "Sleepy", "sleep"])));
    }
}
