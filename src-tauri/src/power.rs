//! Tells when the Mac goes to sleep and when somebody is back at it. A locked screen is neither,
//! and nor are the short moments a sleeping Mac wakes by itself to check the mail.

use std::ptr::NonNull;

use block2::RcBlock;
use objc2_app_kit::{
    NSWorkspace, NSWorkspaceDidWakeNotification, NSWorkspaceWillSleepNotification,
};
use objc2_foundation::{NSNotification, NSNotificationName};

/// Both run on the main thread. macOS waits for `will_sleep` to return before it sleeps, for up
/// to 30 s, so it can finish what it starts. Listens for as long as the app runs.
pub fn watch(will_sleep: impl Fn() + 'static, did_wake: impl Fn() + 'static) {
    // SAFETY: both are constant names that AppKit exports.
    let (sleeps, wakes) = unsafe {
        (
            NSWorkspaceWillSleepNotification,
            NSWorkspaceDidWakeNotification,
        )
    };
    observe(sleeps, will_sleep);
    observe(wakes, did_wake);
}

fn observe(name: &NSNotificationName, run: impl Fn() + 'static) {
    let block = RcBlock::new(move |_: NonNull<NSNotification>| run());
    // SAFETY: with no queue the block runs where the notification is posted, which for these is
    // the main thread. The centre keeps its own copy of the block.
    let observer = unsafe {
        NSWorkspace::sharedWorkspace()
            .notificationCenter()
            .addObserverForName_object_queue_usingBlock(Some(name), None, None, &block)
    };
    std::mem::forget(observer);
}
