mod autosave;
mod commands;
pub mod coreaudio;
mod error;
pub mod mic_driver;
mod power;
pub mod router;
pub mod settings;
pub mod show;
pub mod sleep;
pub mod split;
pub mod stand_in;
pub mod suggest;
mod tray;
pub mod utility;

use std::cell::Cell;
use std::sync::mpsc;
use std::sync::Mutex;
use std::time::Duration;

use tauri::{AppHandle, Emitter, Manager, RunEvent, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;

use commands::devices::{self, AppSettings, OVERVIEW_CHANGED};
use router::Router;
use settings::SettingsStore;

/// Started at login with this flag, so the window stays closed.
const HIDDEN_ARG: &str = "--hidden";
/// A window on made-up data for screenshots, and nothing else: no menu bar item, no
/// devices, no audio engine. Safe to run beside the real app with `open -n`.
const SCREENSHOT_ARG: &str = "--screenshot";
/// Device changes arrive in bursts, and are acted on once the list has been quiet this long.
const SETTLE: Duration = Duration::from_millis(1500);
/// The same, once the GoXLR has come or gone: the sound waits for this.
const GOXLR_SETTLE: Duration = Duration::from_millis(500);

/// How long to wait for quiet. Only a GoXLR that differs from the last look gets the short wait.
/// During an unplug macOS moves the output first and drops the GoXLR about a second later, and
/// acting in between would take that move for the user's choice.
fn settle_time(had_goxlr: bool, has_goxlr: bool) -> Duration {
    if had_goxlr == has_goxlr {
        SETTLE
    } else {
        GOXLR_SETTLE
    }
}

pub fn run() {
    let screenshot = std::env::args().any(|arg| arg == SCREENSHOT_ARG);
    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            Some(vec![HIDDEN_ARG]),
        ))
        .invoke_handler(tauri::generate_handler![
            devices::get_overview,
            devices::create_devices,
            devices::remove_devices,
            devices::set_keep_devices,
            devices::set_use_defaults,
            devices::set_app_channel,
            devices::pick_app,
            devices::dismiss_suggestion,
            devices::set_suggestions,
            devices::set_show_quiet_apps,
            devices::run_show,
            devices::set_asleep,
            devices::set_open_utility,
            devices::set_sleep_with_mac,
            devices::start_utility,
            devices::show_utility,
            devices::restart_utility,
            devices::download_utility,
            devices::restart_engine,
            devices::quit,
            devices::set_design,
            devices::set_friends_hear,
            devices::set_show_in,
            devices::set_start_at_login,
            devices::find_apps,
            devices::install_mic_driver,
            devices::remove_mic_driver,
        ])
        .setup(move |app| {
            let store = SettingsStore::new(app.path().app_data_dir()?);
            let current = store.load();
            app.manage(AppSettings {
                store,
                current: Mutex::new(current),
            });

            app.manage(Router::beside_current_exe());

            if screenshot {
                tray::show_for_screenshot(app.handle());
                return Ok(());
            }
            let handle = app.handle().clone();
            sleep::start(app.state::<AppSettings>().get().asleep, move |before| {
                if let Err(e) = handle.state::<AppSettings>().update(|s| s.asleep = before) {
                    eprintln!("{e}");
                }
            });
            // Said before the window opens, so it never calls the Utility closed for the moment
            // until `watch` starts it.
            if app.state::<AppSettings>().get().open_utility {
                utility::expect_start();
            }
            tray::create(app.handle())?;
            tray::apply_presence(app.handle());
            watch(app.handle().clone());
            follow_mac_sleep(app.handle());
            autosave::start();
            if !std::env::args().any(|arg| arg == HIDDEN_ARG) {
                tray::show(app.handle());
            }
            Ok(())
        })
        .on_window_event(move |window, event| {
            if matches!(event, WindowEvent::Destroyed) && window.label() == tray::MAIN_WINDOW {
                if screenshot {
                    // Nothing else of it is running, so there is nothing to stay for.
                    window.app_handle().exit(0);
                } else {
                    tray::window_closed(window.app_handle());
                }
            }
        })
        .build(tauri::generate_context!())
        .expect("error while building tauri application");

    app.run(move |app, event| match event {
        // Closing the last window is not quitting: the menu bar icon stays.
        // Quit from the menu passes an exit code, and that one goes through.
        RunEvent::ExitRequested { api, code, .. } if code.is_none() => api.prevent_exit(),
        // Un-mutes every routed app on the way out. A sleeping desk sleeps on, and can be woken
        // the next time the app runs.
        RunEvent::Exit => app.state::<Router>().stop(),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } if screenshot => tray::show_for_screenshot(app),
        #[cfg(target_os = "macos")]
        RunEvent::Reopen { .. } => tray::show(app),
        _ => {}
    });
}

/// The Mac waits for the desk to fall asleep. Waking it can take a while, so not on the main thread.
fn follow_mac_sleep(app: &AppHandle) {
    let sleeping = app.clone();
    let waking = app.clone();
    power::watch(
        move || {
            if !sleeping.state::<AppSettings>().get().sleep_with_mac {
                return;
            }
            if let Err(e) = sleep::sleep_with_mac() {
                eprintln!("{e}");
            }
            tray::sync_sleep(&sleeping);
        },
        move || {
            let app = waking.clone();
            std::thread::spawn(move || {
                if let Err(e) = sleep::wake_with_mac() {
                    eprintln!("{e}");
                }
                tray::sync_sleep(&app);
                let _ = app.emit(OVERVIEW_CHANGED, devices::overview(&app, split::status()));
            });
        },
    );
}

/// Checks the devices once now, then only when CoreAudio reports a change.
/// The thread is blocked on the channel in between, so an idle app does nothing.
fn watch(app: AppHandle) {
    let (sender, receiver) = mpsc::channel();
    if let Err(status) = coreaudio::watch_device_list(sender.clone()) {
        eprintln!("Could not listen for audio device changes (CoreAudio error {status})");
    }
    // Stands in for a change, so the first check runs through the same path.
    let _ = sender.send(());

    std::thread::spawn(move || {
        let mut had_mic = split::mic_driver_loaded();
        let mut utility_started = false;
        let mut had_goxlr = false;
        while receiver.recv().is_ok() {
            // An unplug shows in the window at once. What to do about it waits for the burst.
            let now = split::status();
            if now.goxlr.is_none() {
                let _ = app.emit(OVERVIEW_CHANGED, devices::overview(&app, now));
            }
            while receiver
                .recv_timeout(settle_time(had_goxlr, split::goxlr_present()))
                .is_ok()
            {}

            let settings = app.state::<AppSettings>().get();
            let mut status = if settings.keep_devices {
                devices::ensure_if_connected(&settings)
            } else {
                split::retire_replaced(settings.use_defaults)
            }
            .unwrap_or_else(|e| {
                eprintln!("{e}");
                split::status()
            });
            // Once, the first time the GoXLR is there. Somebody who quits the Utility after
            // that meant it.
            if status.goxlr.is_some() && !utility_started {
                utility_started = true;
                if settings.open_utility {
                    utility::start_in_background();
                }
            }
            // The driver's mic just appeared, after an install or an update: with the
            // defaults on it becomes the Mac's input, as the old Chat Mic was. Without the
            // GoXLR it carries nothing, so it waits for the next plug-in.
            let has_mic = split::mic_driver_loaded();
            if has_mic && !had_mic && settings.use_defaults {
                if status.goxlr.is_some() {
                    status = split::apply_defaults().unwrap_or_else(|e| {
                        eprintln!("{e}");
                        status
                    });
                } else {
                    devices::update_mac_devices(&app, stand_in::remember);
                }
            }
            had_mic = has_mic;
            // The engine follows device changes itself; this only makes sure it is
            // running when there are routes, and restarts it if it ever died.
            // Before the output moves back, which waits for it.
            if let Err(e) = devices::sync_routes(&app) {
                eprintln!("{e}");
            }
            if settings.use_defaults {
                let early = Cell::new(None);
                devices::update_mac_devices(&app, |memory| {
                    stand_in::follow_goxlr(memory, |output| {
                        // The window need not wait for the sound, nor the sound for the window.
                        let app = app.clone();
                        let handle = app.clone();
                        early.set(Some(std::thread::spawn(move || {
                            let overview = devices::overview(&handle, split::status());
                            let _ = handle.emit(OVERVIEW_CHANGED, overview);
                        })));
                        app.state::<Router>().prepare_output(output);
                    });
                });
                // Or it could land after the one below, and show the window old news.
                if let Some(early) = early.take() {
                    let _ = early.join();
                }
                status = split::status();
            }
            had_goxlr = status.goxlr.is_some();
            let _ = app.emit(OVERVIEW_CHANGED, devices::overview(&app, status));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_goxlr_that_came_or_went_gets_the_short_wait() {
        assert_eq!(settle_time(false, true), GOXLR_SETTLE);
        assert_eq!(settle_time(true, false), GOXLR_SETTLE);
        assert_eq!(settle_time(true, true), SETTLE);
        assert_eq!(settle_time(false, false), SETTLE);
    }
}
