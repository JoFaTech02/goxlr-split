//! Puts the desk to sleep by loading the user's own Sleep profile, the way the Utility switches
//! profiles: faders and lights change in one go and the GoXLR moves its own motors. Waking loads
//! the profile that was active, as it is saved. Sleep itself is never saved into it.
//!
//! The Utility remembers Sleep as the profile to start with, so a desk that is plugged in again
//! goes straight to it. What Wake goes back to is kept in the settings, as the desk can sleep for
//! longer than this app runs.

use std::sync::{Mutex, OnceLock};
use std::time::Instant;

use serde::{Deserialize, Serialize};

use crate::show;
use crate::utility::{self, Connection, Desk, UtilityError};

/// The Utility profile loaded for sleep: lights off, faders at 0. TC-Helicon ships one by this name.
pub const SLEEP_PROFILE: &str = "Sleep";

/// What Wake goes back to.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Before {
    pub serial: String,
    pub profile: String,
}

struct Asleep {
    before: Before,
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

type Keep = Box<dyn Fn(Option<Before>) + Send + Sync>;

/// Writes what Wake goes back to where it outlives the app. None once the desk is awake.
static KEEP: OnceLock<Keep> = OnceLock::new();

/// Takes up a sleep from before the app started. If the desk has been woken since, the first look
/// at it tells.
pub fn start(before: Option<Before>, keep: impl Fn(Option<Before>) + Send + Sync + 'static) {
    if let Ok(mut asleep) = ASLEEP.lock() {
        *asleep = before.map(|before| Asleep {
            before,
            since: Some(Instant::now()),
        });
    }
    let _ = KEEP.set(Box::new(keep));
}

/// Called with the lock held, so two changes at once are kept in the order they were made.
fn change(asleep: &mut Option<Asleep>, to: Option<Asleep>) {
    *asleep = to;
    if let Some(keep) = KEEP.get() {
        keep(asleep.as_ref().map(|asleep| asleep.before.clone()));
    }
}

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
        change(&mut asleep, None);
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
        change(
            &mut asleep,
            Some(Asleep {
                before: Before {
                    serial: desk.serial.clone(),
                    profile: desk.profile.clone(),
                },
                since: None,
            }),
        );
    }
    // A whole profile, as the Utility loads one. Faders set one by one, in steps or apart from
    // the lights, all felt rougher on the desk than this. While asleep, the Sleep profile's
    // routing and mic settings apply too.
    let loaded = Connection::open(&desk.serial).and_then(|mut c| c.load_profile(SLEEP_PROFILE));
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
    // The profile as saved, as if picked in the Utility: colours, faders and knobs all come
    // from it.
    Connection::open(&before.serial)?.load_profile(&before.profile)?;
    if let Ok(mut asleep) = ASLEEP.lock() {
        change(&mut asleep, None);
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

    fn before() -> Before {
        Before {
            serial: "S1".to_string(),
            profile: "JoFaTech".to_string(),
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
            before: before(),
            since: Some(start),
        };
        assert!(asleep.was_woken(&on_profile("JoFaTech"), later));
        assert!(!asleep.was_woken(&on_profile("Sleep"), later));
    }

    #[test]
    fn a_look_from_before_the_desk_slept_does_not_wake_it() {
        let start = Instant::now();
        let mut asleep = Asleep {
            before: before(),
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
