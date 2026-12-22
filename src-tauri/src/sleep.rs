//! Puts the desk to sleep by loading the user's own Sleep profile, the way the Utility switches
//! profiles: faders and lights change in one go and the GoXLR moves its own motors. Waking loads
//! the profile that was active, as it is saved. Sleep itself is never saved into it.

use std::sync::Mutex;

use crate::show;
use crate::utility::{self, Connection, Desk, UtilityError};

/// The Utility profile loaded for sleep: lights off, faders at 0. TC-Helicon ships one by this name.
pub const SLEEP_PROFILE: &str = "Sleep";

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
        // Set before the command, so a failure half way can still be woken from. The lock is not
        // held through the command: the menu reads it on the main thread.
        *asleep = Some(desk.clone());
    }
    // A whole profile, as the Utility loads one. Faders set one by one, in steps or apart from
    // the lights, all felt rougher on the desk than this. While asleep, the Sleep profile's
    // routing and mic settings apply too.
    Connection::open(&desk.serial)?.load_profile(SLEEP_PROFILE)
}

pub fn wake() -> Result<(), UtilityError> {
    let Some(before) = ASLEEP.lock().map_err(|_| UtilityError::NotRunning)?.clone() else {
        return Ok(());
    };
    // The profile as saved, as if picked in the Utility: colours, faders and knobs all come
    // from it.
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
