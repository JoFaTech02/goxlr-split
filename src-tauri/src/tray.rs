use std::process::Command;
use std::sync::Mutex;

use tauri::{
    menu::{CheckMenuItem, Menu, MenuItem, PredefinedMenuItem},
    tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent},
    AppHandle, Emitter, Manager, WebviewWindowBuilder, Wry,
};

use crate::commands::devices::{self, AppSettings, OVERVIEW_CHANGED};
use crate::router::Router;
use crate::split::Status;
use crate::{show, sleep, split};

pub const MAIN_WINDOW: &str = "main";

const TRAY_ID: &str = "main";
const OPEN_ID: &str = "open-window";
const UTILITY_ID: &str = "open-utility";
const SHOW_ID: &str = "run-show";
const SLEEP_ID: &str = "sleep";
const QUIT_ID: &str = "quit";
const TOOLTIP: &str = "GoXLR Split";
const TEXT_OPEN: &str = "Open GoXLR Split";
const TEXT_CONNECTED: &str = "connected";
const TEXT_UTILITY: &str = "Open GoXLR Utility";
const TEXT_RUN_SHOW: &str = "Run the Fader Show";
const TEXT_SLEEP: &str = "Sleep Mode";
const TEXT_QUIT: &str = "Quit";
const TEXT_NOT_FOUND: &str = "GoXLR not found";
/// The mixer itself: faders, mutes and the routing table live there, not here.
const UTILITY_APP: &str = "GoXLR Utility";

/// The colour behind the transparent title bar. It must match the page's top bar.
const LIGHT_BACKGROUND: (u8, u8, u8) = (245, 245, 247);
const DARK_BACKGROUND: (u8, u8, u8) = (27, 27, 30);

/// What the menu last said, so an unchanged menu is left alone. Replacing it while
/// the pointer is on its way to it is what once made the icon feel laggy.
struct TrayState {
    summary: Mutex<String>,
    /// Kept so its tick can follow a switch made in the window.
    sleep: Mutex<Option<CheckMenuItem<Wry>>>,
}

pub fn create(app: &AppHandle) -> tauri::Result<()> {
    app.manage(TrayState {
        summary: Mutex::new(String::new()),
        sleep: Mutex::new(None),
    });

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(tauri::include_image!("icons/tray-icon@2x.png"))
        .icon_as_template(true)
        .tooltip(TOOLTIP)
        .menu(&build_menu(app, TEXT_NOT_FOUND)?)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            // Always "open": it brings the window forward when it is already there. A label that
            // flipped between open and close went stale, because the menu is only rebuilt on a status change.
            OPEN_ID => show(app),
            UTILITY_ID => open_utility(),
            SHOW_ID => run_show(),
            SLEEP_ID => switch_sleep(app.clone()),
            QUIT_ID => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                toggle(tray.app_handle());
            }
        })
        .build(app)?;

    Ok(())
}

/// One line for the top of the menu. When all is well it says so and nothing more;
/// a count of devices only appears when some of them need attention.
pub fn summary(status: &Status) -> String {
    let Some(name) = &status.goxlr else {
        return TEXT_NOT_FOUND.to_string();
    };
    let missing = status
        .devices
        .iter()
        .filter(|d| d.state != crate::split::DeviceState::Ok)
        .count();
    match missing {
        0 => format!("{name} {TEXT_CONNECTED}"),
        1 => format!("{name} {TEXT_CONNECTED}  -  1 device needs attention"),
        n => format!("{name} {TEXT_CONNECTED}  -  {n} devices need attention"),
    }
}

/// Brings the menu's status line up to date. Routing apps is the window's job: a
/// menu of every app and every output was a second, worse copy of it.
pub fn refresh(app: &AppHandle, status: &Status) {
    let line = summary(status);
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    let Ok(mut known) = state.summary.lock() else {
        return;
    };
    if *known == line {
        return;
    }
    known.clone_from(&line);
    drop(known);

    let result = build_menu(app, &line).and_then(|menu| match app.tray_by_id(TRAY_ID) {
        Some(tray) => tray.set_menu(Some(menu)),
        None => Ok(()),
    });
    report(result);
}

fn build_menu(app: &AppHandle, status_line: &str) -> tauri::Result<Menu<Wry>> {
    // Disabled: it is there to be read, not clicked.
    let status = MenuItem::new(app, status_line, false, None::<&str>)?;
    let open = MenuItem::with_id(app, OPEN_ID, TEXT_OPEN, true, None::<&str>)?;
    let utility = MenuItem::with_id(app, UTILITY_ID, TEXT_UTILITY, true, None::<&str>)?;
    let run_show = MenuItem::with_id(app, SHOW_ID, TEXT_RUN_SHOW, true, None::<&str>)?;
    let sleep_mode = CheckMenuItem::with_id(
        app,
        SLEEP_ID,
        TEXT_SLEEP,
        true,
        sleep::is_asleep(),
        None::<&str>,
    )?;
    if let Some(state) = app.try_state::<TrayState>() {
        if let Ok(mut kept) = state.sleep.lock() {
            *kept = Some(sleep_mode.clone());
        }
    }
    let quit = MenuItem::with_id(app, QUIT_ID, TEXT_QUIT, true, None::<&str>)?;
    Menu::with_items(
        app,
        &[
            &status,
            &PredefinedMenuItem::separator(app)?,
            &open,
            &utility,
            &PredefinedMenuItem::separator(app)?,
            &run_show,
            &sleep_mode,
            &PredefinedMenuItem::separator(app)?,
            &quit,
        ],
    )
}

fn open_utility() {
    if let Err(e) = Command::new("open").args(["-a", UTILITY_APP]).spawn() {
        eprintln!("Could not open the {UTILITY_APP}: {e}");
    }
}

/// Menu events arrive on the main thread, and the show takes twelve seconds.
fn run_show() {
    std::thread::spawn(|| {
        if let Err(e) = show::run() {
            eprintln!("{e}");
        }
    });
}

/// The talk with the Utility can take a moment, so not on the main thread.
fn switch_sleep(app: AppHandle) {
    std::thread::spawn(move || {
        let result = if sleep::is_asleep() {
            sleep::wake()
        } else {
            sleep::sleep()
        };
        if let Err(e) = result {
            eprintln!("{e}");
        }
        sync_sleep(&app);
        let _ = app.emit(OVERVIEW_CHANGED, devices::overview(&app, split::status()));
    });
}

/// The menu ticks itself when clicked, also when the switch then fails. This sets the tick
/// to what the desk really is.
pub fn sync_sleep(app: &AppHandle) {
    let Some(state) = app.try_state::<TrayState>() else {
        return;
    };
    let item = state.sleep.lock().ok().and_then(|kept| kept.clone());
    if let Some(item) = item {
        report(item.set_checked(sleep::is_asleep()));
    }
}

pub fn show(app: &AppHandle) {
    report(open_window(app, false));
}

/// The window on made-up data. The page reads the flag before any of its own code runs.
pub fn show_for_screenshot(app: &AppHandle) {
    report(open_window(app, true));
}

pub fn toggle(app: &AppHandle) {
    match app.get_webview_window(MAIN_WINDOW) {
        // Closing unloads the web view, so a closed window costs no memory.
        Some(window) => report(window.close()),
        None => show(app),
    }
}

/// The window is gone: nobody is watching the level meters any more.
pub fn window_closed(app: &AppHandle) {
    app.state::<Router>().set_meters(false);
}

fn open_window(app: &AppHandle, screenshot: bool) -> tauri::Result<()> {
    let window = match app.get_webview_window(MAIN_WINDOW) {
        Some(window) => window,
        None => {
            let Some(config) = app
                .config()
                .app
                .windows
                .iter()
                .find(|w| w.label == MAIN_WINDOW)
            else {
                return Ok(());
            };
            // Built in the saved theme, and the page gets it before its own code runs, so a
            // dark window never opens light for a moment.
            let theme = app.state::<AppSettings>().get().theme;
            let (window_theme, background) = design(&theme);
            let mut builder = WebviewWindowBuilder::from_config(app, config)?
                .theme(window_theme)
                .initialization_script(page_theme(&theme));
            if let Some(background) = background {
                builder = builder.background_color(background);
            }
            if screenshot {
                builder = builder.initialization_script(screenshot_flag(&theme));
            }
            builder.build()?
        }
    };
    apply_design(app);
    window.unminimize()?;
    window.show()?;
    window.set_focus()?;
    if !screenshot {
        app.state::<Router>().set_meters(true);
    }
    Ok(())
}

/// Shows the app in the menu bar, the Dock, or both. With the Dock icon alone, clicking it
/// brings the window back; with the menu bar icon alone, the app stays out of the Dock.
pub fn apply_presence(app: &AppHandle) {
    let place = app.state::<AppSettings>().get().show_in;
    let (dock, menu_bar) = match place.as_str() {
        "dock" => (true, false),
        "both" => (true, true),
        _ => (false, true),
    };
    #[cfg(target_os = "macos")]
    report(app.set_activation_policy(if dock {
        tauri::ActivationPolicy::Regular
    } else {
        tauri::ActivationPolicy::Accessory
    }));
    if let Some(tray) = app.tray_by_id(TRAY_ID) {
        report(tray.set_visible(menu_bar));
    }
}

/// The parts of the design that live outside the page: the native title bar's look, the
/// colour behind it. The page handles its own colours.
pub fn apply_design(app: &AppHandle) {
    let Some(window) = app.get_webview_window(MAIN_WINDOW) else {
        return;
    };
    let (theme, background) = design(&app.state::<AppSettings>().get().theme);
    report(window.set_theme(theme));
    report(window.set_background_color(background));
}

/// The title bar's look and the colour behind the page for a saved theme. "system" follows
/// the Mac: the title bar then brings its own matching background.
fn design(theme: &str) -> (Option<tauri::Theme>, Option<tauri::window::Color>) {
    let color = |(r, g, b): (u8, u8, u8)| Some(tauri::window::Color(r, g, b, 255));
    match theme {
        "dark" => (Some(tauri::Theme::Dark), color(DARK_BACKGROUND)),
        "light" => (Some(tauri::Theme::Light), color(LIGHT_BACKGROUND)),
        _ => (None, None),
    }
}

/// Sets the page's theme before any of its own code runs, as `App.tsx` does once it has loaded.
fn page_theme(theme: &str) -> String {
    let theme = serde_json::to_string(theme).unwrap_or_else(|_| "\"light\"".into());
    format!("document.documentElement.dataset.theme = {theme};")
}

/// Screenshot mode, as the page sees it. It keeps the theme from the settings, so the page
/// matches the title bar that `apply_design` gives the window.
fn screenshot_flag(theme: &str) -> String {
    let theme = serde_json::to_string(theme).unwrap_or_else(|_| "null".into());
    format!("window.{SCREENSHOT_FLAG} = {{ theme: {theme} }};")
}

/// Read by `src/lib/screenshot.ts`.
const SCREENSHOT_FLAG: &str = "__GOXLR_SPLIT_SCREENSHOT__";

fn report(result: tauri::Result<()>) {
    if let Err(error) = result {
        eprintln!("Could not update the menu bar item: {error}");
    }
}
