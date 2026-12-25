//! Puts the desk to sleep by loading the user's own Sleep profile, the way the Utility switches
//! profiles: faders and lights change in one go and the GoXLR moves its own motors. Waking loads
//! the profile that was active, which is saved right before, so the desk comes back as it was left.
//! Sleep itself is never saved into it.

use std::sync::Mutex;
use std::time::Instant;

use crate::show;
use crate::utility::{self, Connection, Desk, UtilityError};

/// The Utility profile loaded for sleep: lights off, faders at 0. TC-Helicon ships one by this name.
pub const SLEEP_PROFILE: &str = "Sleep";

struct Asleep {
    /// The desk as it was when it went to sleep.
    before: Desk,
    /// When the Sleep profile was in place. None while it is still being loaded.
    since: Option<Instant>,
}

impl Asleep {
    /// The Utility loads a profile by itself too: when it starts, when the GoXLR is plugged in and
    /// when the Mac sleeps or wakes, if it is set to. Only a look that began after the Sleep
    /// profile was in place can tell.
    fn was_woken(&self, desk: &Desk, looked: Instant) -> bool {
        self.since.is_some_and(|since| looked > since) && desk.profile != SLEEP_PROFILE
    }
}

/// None while the desk is awake.
static ASLEEP: Mutex<Option<Asleep>> = Mutex::new(None);

pub fn is_asleep() -> bool {
    ASLEEP.lock().is_ok_and(|asleep| asleep.is_some())
}

/// Takes in a desk read at `looked`. True when it turns out something else woke it.
pub fn notice(desk: &Desk, looked: Instant) -> bool {
    let Ok(mut asleep) = ASLEEP.lock() else {
        return false;
    };
    let woken = asleep
        .as_ref()
        .is_some_and(|asleep| asleep.was_woken(desk, looked));
    if woken {
        *asleep = None;
    }
    woken
}

pub fn can_sleep(desk: &Desk) -> bool {
    desk.profiles.iter().any(|p| p == SLEEP_PROFILE)
}

pub fn sleep() -> Result<(), UtilityError> {
    // The show puts everything back at its end, which would wake the desk.
    if show::is_running() {
        return Err(UtilityError::ShowRunning);
    }
    let looked = Instant::now();
    let desk = utility::desk()?;
    if !can_sleep(&desk) {
        return Err(UtilityError::NoSleepProfile);
    }
    notice(&desk, looked);
    if is_asleep() {
        return Ok(());
    }
    let mut connection = Connection::open(&desk.serial)?;
    // Waking loads the profile from disk, so what is not in it yet would be lost.
    if desk.profile != SLEEP_PROFILE {
        connection.save_profile()?;
    }
    {
        let mut asleep = ASLEEP.lock().map_err(|_| UtilityError::NotRunning)?;
        if asleep.is_some() {
            return Ok(());
        }
        // Set before the command, so a failure half way can still be woken from. The lock is not
        // held through the command: the menu reads it on the main thread.
        *asleep = Some(Asleep {
            before: desk.clone(),
            since: None,
        });
    }
    // A whole profile, as the Utility loads one. Faders set one by one, in steps or apart from
    // the lights, all felt rougher on the desk than this. While asleep, the Sleep profile's
    // routing and mic settings apply too.
    let loaded = connection.load_profile(SLEEP_PROFILE);
    // Also after a failure: the next look then tells whether the desk sleeps or not.
    if let Ok(mut asleep) = ASLEEP.lock() {
        if let Some(asleep) = asleep.as_mut() {
            asleep.since = Some(Instant::now());
        }
    }
    loaded
}

pub fn wake() -> Result<(), UtilityError> {
    let looked = Instant::now();
    let now = utility::desk();
    // Loading the profile again would throw away what was changed since something else woke it.
    if now.is_ok_and(|desk| notice(&desk, looked)) {
        return Ok(());
    }
    let before = match ASLEEP
        .lock()
        .map_err(|_| UtilityError::NotRunning)?
        .as_ref()
    {
        Some(asleep) => asleep.before.clone(),
        None => return Ok(()),
    };
    // As if picked in the Utility: colours, faders and knobs all come from the saved profile.
    Connection::open(&before.serial)?.load_profile(&before.profile)?;
    if let Ok(mut asleep) = ASLEEP.lock() {
        *asleep = None;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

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

    fn on_profile(profile: &str) -> Desk {
        Desk {
            profile: profile.to_string(),
            ..desk_with(&["JoFaTech", "Sleep"])
        }
    }

    #[test]
    fn a_desk_woken_by_something_else_is_not_asleep() {
        let start = Instant::now();
        let later = start + Duration::from_secs(1);
        let asleep = Asleep {
            before: on_profile("JoFaTech"),
            since: Some(start),
        };
        assert!(asleep.was_woken(&on_profile("JoFaTech"), later));
        assert!(!asleep.was_woken(&on_profile("Sleep"), later));
    }

    #[test]
    fn a_look_from_before_the_desk_slept_does_not_wake_it() {
        let start = Instant::now();
        let mut asleep = Asleep {
            before: on_profile("JoFaTech"),
            since: None,
        };
        assert!(!asleep.was_woken(&on_profile("JoFaTech"), start));
        asleep.since = Some(start + Duration::from_secs(1));
        assert!(!asleep.was_woken(&on_profile("JoFaTech"), start));
    }

    #[test]
    fn the_desk_sleeps_only_with_a_profile_named_sleep() {
        assert!(can_sleep(&desk_with(&["JoFaTech", "Sleep"])));
        assert!(!can_sleep(&desk_with(&["JoFaTech", "Sleepy", "sleep"])));
    }
}
