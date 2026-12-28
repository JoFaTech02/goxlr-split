use std::sync::{Mutex, PoisonError};
use std::time::Instant;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_autostart::ManagerExt;
use tauri_plugin_dialog::DialogExt;

use crate::coreaudio::Direction;
use crate::error::AppError;
use crate::mic_driver;
use crate::router::{self, AudioApp, Router, RuleState};
use crate::settings::{Route, Settings, SettingsStore};
use crate::show;
use crate::sleep;
use crate::split::{self, SplitError, Status, DEFAULT_OUTPUT_LABEL, SPECS};
use crate::stand_in::{self, Memory};
use crate::suggest;
use crate::tray;
use crate::utility::{self, Desk, MixerChannel, UtilityError, UtilityState};

pub const OVERVIEW_CHANGED: &str = "overview-changed";
pub const LEVELS: &str = "levels";
/// The mic has a fader too. It is not an output, but it belongs on the board.
const MIC_CHANNEL: &str = "Mic";

pub struct AppSettings {
    pub store: SettingsStore,
    pub current: Mutex<Settings>,
}

impl AppSettings {
    pub fn get(&self) -> Settings {
        self.current.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Saves first, so what is in memory never runs ahead of what is on disk.
    pub fn update(&self, change: impl FnOnce(&mut Settings)) -> Result<(), AppError> {
        // Held through the save, so two changes at once cannot undo each other.
        let mut current = self.current.lock().unwrap_or_else(PoisonError::into_inner);
        let mut settings = current.clone();
        change(&mut settings);
        self.store.save(&settings)?;
        *current = settings;
        Ok(())
    }
}

/// One row of the Apps list: a routed app, a running app that uses sound, or both.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AppRow {
    pub bundle_id: String,
    pub name: String,
    pub icon: Option<String>,
    /// The output it is sent to. System means it is not routed at all.
    pub channel: String,
    pub running: bool,
    /// True while it is making sound right now, routed or not.
    pub playing: bool,
    /// True while its sound is being caught and replayed.
    pub active: bool,
    pub error: Option<String>,
    /// Where an app like this probably belongs, while it is on System and the user has not said no.
    pub suggestion: Option<String>,
    /// Why, so the window can say so.
    pub suggestion_reason: Option<suggest::Reason>,
}

/// Everything the window shows, sent as one value so it can never be half updated.
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub status: Status,
    /// The five outputs as the mixer has them: fader, name, mute, volume.
    /// Plain channel names when the GoXLR Utility is not running.
    /// Unless it is ready, `mixer` is the layout the Utility last had.
    pub utility: UtilityState,
    /// Apps are routed, and what routes them has died.
    pub engine_stopped: bool,
    pub mixer: Vec<MixerChannel>,
    /// What the Chat Mic carries besides the mic: what others on a call hear too.
    /// Empty when nothing is, or when the GoXLR Utility is not running to ask.
    pub chat_mic_extras: Vec<String>,
    /// The desk is asleep: the Sleep profile is loaded.
    pub asleep: bool,
    /// The Utility runs and has a profile named Sleep to take the colours from.
    pub can_sleep: bool,
    /// GoXLR Split's own Chat Mic driver, against the copy inside the app.
    pub mic_driver: mic_driver::DriverState,
    pub apps: Vec<AppRow>,
    pub keep_devices: bool,
    pub use_defaults: bool,
    pub start_at_login: bool,
    pub suggestions: bool,
    pub show_quiet_apps: bool,
    pub theme: String,
    pub live_levels: bool,
    pub show_in: String,
    /// Start the GoXLR Utility along with this app.
    pub open_utility: bool,
    pub sleep_with_mac: bool,
}

/// `known` is what the engine found: running apps that use sound, and the routed
/// apps it could locate. A routed app it could not find (uninstalled) still gets
/// a row, so the route can be seen and removed.
fn app_rows(
    routes: &[Route],
    known: &[AudioApp],
    states: &[RuleState],
    // None when the user has turned suggestions off altogether.
    dismissed: Option<&[String]>,
) -> Vec<AppRow> {
    let row = |bundle_id: &str, name: &str, found: Option<&AudioApp>| {
        let route = routes.iter().find(|r| r.bundle_id == bundle_id);
        let declined = dismissed.is_none_or(|list| list.iter().any(|id| id == bundle_id));
        let suggestion = suggest::suggest(
            bundle_id,
            found.and_then(|a| a.category.as_deref()),
            found.is_some_and(|a| a.using_mic),
        )
        .filter(|_| route.is_none() && !declined);
        let state = states.iter().find(|s| s.bundle_id == bundle_id);
        AppRow {
            bundle_id: bundle_id.to_string(),
            name: name.to_string(),
            icon: found.and_then(|a| a.icon.clone()),
            channel: route.map_or(DEFAULT_OUTPUT_LABEL.to_string(), |r| r.channel.clone()),
            running: found.is_some_and(|a| a.running),
            playing: found.is_some_and(|a| a.playing),
            active: state.is_some_and(|s| s.active),
            error: state.and_then(|s| s.error.clone()),
            suggestion: suggestion.map(|s| s.channel.to_string()),
            suggestion_reason: suggestion.map(|s| s.reason),
        }
    };
    let mut rows: Vec<AppRow> = known
        .iter()
        .map(|app| row(&app.bundle_id, &app.name, Some(app)))
        .collect();
    rows.extend(
        routes
            .iter()
            .filter(|route| !known.iter().any(|a| a.bundle_id == route.bundle_id))
            .map(|route| row(&route.bundle_id, &route.name, None)),
    );
    // A known app that is neither running, routed nor open for a suggestion has no business in the list.
    rows.retain(|row| {
        row.running || row.channel != DEFAULT_OUTPUT_LABEL || row.suggestion.is_some()
    });
    rows.sort_by_key(|row| row.name.to_lowercase());
    rows
}

fn output_labels() -> Vec<&'static str> {
    SPECS
        .iter()
        .filter(|spec| spec.direction == Direction::Output)
        .map(|spec| spec.label)
        .collect()
}

fn mixer_labels() -> Vec<&'static str> {
    let mut labels = vec![MIC_CHANNEL];
    labels.extend(output_labels());
    labels
}

/// Keeps the fader layout for the next time the Utility is closed. Not the Sleep profile's: the
/// Utility can be set to load that one as it quits, and it is not how the desk is used.
fn remember_faders(settings: &AppSettings, mixer: &[MixerChannel], desk: &Desk) {
    if sleep::is_asleep() || desk.profile == sleep::SLEEP_PROFILE {
        return;
    }
    let faders = utility::fader_places(mixer);
    if faders.is_empty() || settings.get().faders == faders {
        return;
    }
    if let Err(e) = settings.update(|s| s.faders = faders) {
        eprintln!("{e}");
    }
}

/// Builds what the window shows, and brings the menu bar menu in line with it.
pub fn overview(app: &AppHandle, status: Status) -> Overview {
    let settings = app.state::<AppSettings>().get();
    let router = app.state::<Router>();
    let routed: Vec<String> = settings
        .routes
        .iter()
        .map(|r| r.bundle_id.clone())
        .collect();
    // The routed apps are listed running or not. Anything else shows up when it runs and
    // uses sound, and that is also when it may get a suggestion.
    let wanted = routed;

    // The mixer before the desk: a Utility on its way out goes from the user's profile to Sleep,
    // so a desk that is still on the user's profile vouches for the mixer read before it.
    let labels = mixer_labels();
    let (live, utility) = utility::look(&labels, status.goxlr.is_some());
    let looked = Instant::now();
    let desk = utility::desk().ok();
    if desk
        .as_ref()
        .is_some_and(|desk| sleep::notice(desk, looked))
    {
        tray::sync_sleep(app);
    }
    if let (Some(mixer), Some(desk)) = (&live, &desk) {
        remember_faders(&app.state::<AppSettings>(), mixer, desk);
    }
    let overview = Overview {
        status,
        utility,
        engine_stopped: router.has_died(),
        mixer: live.unwrap_or_else(|| utility::remembered_channels(&labels, &settings.faders)),
        chat_mic_extras: desk
            .as_ref()
            .map(|desk| desk.chat_mic_extras())
            .unwrap_or_default(),
        asleep: sleep::is_asleep(),
        can_sleep: desk.as_ref().is_some_and(sleep::can_sleep),
        mic_driver: mic_driver::state(&bundled_driver(app), split::mic_driver_loaded()),
        apps: app_rows(
            &settings.routes,
            &router.list_apps(&wanted),
            &router.states(),
            settings
                .suggestions
                .then_some(settings.dismissed_suggestions.as_slice()),
        ),
        keep_devices: settings.keep_devices,
        use_defaults: settings.use_defaults,
        start_at_login: app.autolaunch().is_enabled().unwrap_or(false),
        suggestions: settings.suggestions,
        show_quiet_apps: settings.show_quiet_apps,
        theme: settings.theme.clone(),
        live_levels: settings.live_levels,
        show_in: settings.show_in.clone(),
        open_utility: settings.open_utility,
        sleep_with_mac: settings.sleep_with_mac,
    };
    tray::refresh(app, &overview.status);
    overview
}

/// Starts, updates or stops the audio engine to match the saved routes and the mic driver.
pub fn sync_routes(app: &AppHandle) -> Result<(), AppError> {
    let rules = router::rules_from(&app.state::<AppSettings>().get().routes);
    let handle = app.clone();
    app.state::<Router>()
        .sync(&rules, split::mic_driver_loaded(), move |levels| {
            let _ = match levels {
                Some(levels) => handle.emit(LEVELS, levels),
                None => handle.emit(OVERVIEW_CHANGED, overview(&handle, split::status())),
            };
        })?;
    Ok(())
}

/// Sends one app to one output. System removes the route: that is where sound goes anyway.
pub fn route_app(
    app: &AppHandle,
    bundle_id: String,
    name: String,
    channel: String,
) -> Result<Overview, AppError> {
    app.state::<AppSettings>().update(|s| {
        s.routes.retain(|route| route.bundle_id != bundle_id);
        if channel != DEFAULT_OUTPUT_LABEL {
            s.routes.push(Route {
                bundle_id,
                name,
                channel,
            });
        }
    })?;
    sync_routes(app)?;
    Ok(overview(app, split::status()))
}

/// With the GoXLR unplugged there is nothing to create, which is not an error here.
pub fn ensure_if_connected(settings: &Settings) -> Result<Status, SplitError> {
    match split::ensure(settings.use_defaults) {
        Err(SplitError::NoGoxlr) => Ok(split::status()),
        other => other,
    }
}

/// Async like every command here that builds the overview: it starts a process and asks the
/// Utility, about 0.15 s, and plain commands run on the main thread, where that freezes the
/// window and the menu bar icon.
#[tauri::command]
pub async fn get_overview(app: AppHandle) -> Overview {
    overview(&app, split::status())
}

#[tauri::command]
pub async fn create_devices(
    app: AppHandle,
    settings: State<'_, AppSettings>,
) -> Result<Overview, AppError> {
    let status = split::ensure(settings.get().use_defaults)?;
    Ok(overview(&app, status))
}

/// Also stops keeping them in place, or the watcher would put them straight back.
#[tauri::command]
pub async fn remove_devices(
    app: AppHandle,
    settings: State<'_, AppSettings>,
) -> Result<Overview, AppError> {
    settings.update(|s| s.keep_devices = false)?;
    Ok(overview(&app, split::remove_all()?))
}

#[tauri::command]
pub async fn set_keep_devices(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    keep: bool,
) -> Result<Overview, AppError> {
    settings.update(|s| s.keep_devices = keep)?;
    let status = if keep {
        ensure_if_connected(&settings.get())?
    } else {
        split::status()
    };
    Ok(overview(&app, status))
}

/// Lets `change` work on what is remembered about the Mac's own devices, and saves the result.
pub fn update_mac_devices(app: &AppHandle, change: impl FnOnce(&mut Memory)) {
    let settings = app.state::<AppSettings>();
    let before = settings.get().mac_devices;
    let mut memory = before.clone();
    change(&mut memory);
    if memory != before {
        if let Err(e) = settings.update(|s| s.mac_devices = memory) {
            eprintln!("{e}");
        }
    }
}

/// Turning it on applies it now, or at the next plug-in when the GoXLR is not there: its
/// devices carry nothing without it. Turning it off leaves the Mac's defaults as
/// they are: there is no "before" worth guessing at.
#[tauri::command]
pub async fn set_use_defaults(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    enabled: bool,
) -> Result<Overview, AppError> {
    let mut status = split::status();
    if enabled {
        update_mac_devices(&app, stand_in::remember);
        if status.goxlr.is_some() {
            status = split::apply_defaults()?;
        }
    }
    settings.update(|s| s.use_defaults = enabled)?;
    Ok(overview(&app, status))
}

#[tauri::command]
pub async fn set_app_channel(
    app: AppHandle,
    bundle_id: String,
    name: String,
    channel: String,
) -> Result<Overview, AppError> {
    route_app(&app, bundle_id, name, channel)
}

#[tauri::command]
pub async fn set_suggestions(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    enabled: bool,
) -> Result<Overview, AppError> {
    settings.update(|s| s.suggestions = enabled)?;
    Ok(overview(&app, split::status()))
}

#[tauri::command]
pub async fn set_show_quiet_apps(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    enabled: bool,
) -> Result<Overview, AppError> {
    settings.update(|s| s.show_quiet_apps = enabled)?;
    Ok(overview(&app, split::status()))
}

/// The Open button on the mixer, when the Utility is closed.
#[tauri::command]
pub async fn start_utility(app: AppHandle) -> Result<Overview, AppError> {
    utility::start_in_background();
    Ok(overview(&app, split::status()))
}

/// The Open button in Setup. Answers when the window is up.
#[tauri::command]
pub async fn show_utility() -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(utility::open_window)
        .await
        .map_err(|e| UtilityError::Refused(e.to_string()))?;
    Ok(())
}

/// The Restart button on the mixer, when the Utility runs but is of no use.
#[tauri::command]
pub async fn restart_utility(app: AppHandle) -> Result<Overview, AppError> {
    utility::restart_in_background();
    Ok(overview(&app, split::status()))
}

#[tauri::command]
pub async fn download_utility() -> Result<(), AppError> {
    Ok(utility::open_download_page()?)
}

#[tauri::command]
pub async fn restart_engine(app: AppHandle) -> Result<Overview, AppError> {
    sync_routes(&app)?;
    Ok(overview(&app, split::status()))
}

#[tauri::command]
pub fn quit(app: AppHandle) {
    app.exit(0);
}

#[tauri::command]
pub async fn set_sleep_with_mac(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    enabled: bool,
) -> Result<Overview, AppError> {
    settings.update(|s| s.sleep_with_mac = enabled)?;
    Ok(overview(&app, split::status()))
}

#[tauri::command]
pub async fn set_open_utility(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    enabled: bool,
) -> Result<Overview, AppError> {
    settings.update(|s| s.open_utility = enabled)?;
    Ok(overview(&app, split::status()))
}

/// How the window looks: theme, and live levels on the bars. Applied at once.
#[tauri::command]
pub async fn set_design(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    theme: String,
    live_levels: bool,
) -> Result<Overview, AppError> {
    if !crate::settings::THEMES.contains(&theme.as_str()) {
        return Err(AppError::NotAllowed(format!("The theme \"{theme}\"")));
    }
    settings.update(|s| {
        s.theme = theme;
        s.live_levels = live_levels;
    })?;
    tray::apply_design(&app);
    Ok(overview(&app, split::status()))
}

/// Where the app lives: the menu bar, the Dock, or both. Applied at once.
#[tauri::command]
pub async fn set_show_in(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    place: String,
) -> Result<Overview, AppError> {
    if !crate::settings::PLACES.contains(&place.as_str()) {
        return Err(AppError::NotAllowed(format!("\"{place}\"")));
    }
    settings.update(|s| s.show_in = place)?;
    tray::apply_presence(&app);
    Ok(overview(&app, split::status()))
}

/// Adds one of the Mac's channels to what others on a call hear, or takes it out, and saves
/// the GoXLR profile so the change survives a restart of the Utility.
/// This is the Chat Mic column of the GoXLR's routing table: what Discord and other call apps hear.
#[tauri::command]
pub async fn set_friends_hear(
    app: AppHandle,
    source: String,
    on: bool,
) -> Result<Overview, AppError> {
    if !utility::FRIEND_SOURCES.contains(&source.as_str()) {
        return Err(AppError::NotAllowed(source));
    }
    // The save below would write the sleeping desk's zeros into the user's profile.
    if sleep::is_asleep() {
        return Err(UtilityError::Asleep.into());
    }
    let desk = utility::desk()?;
    let mut connection = utility::Connection::open(&desk.serial)?;
    connection.set_chat_mic_source(&source, on)?;
    // Saved at once: a switch that quietly flipped back after a restart of the Utility
    // would put music back into calls without anyone noticing.
    connection.save_profile()?;
    Ok(overview(&app, split::status()))
}

/// The copy of the driver inside the app.
fn bundled_driver(app: &AppHandle) -> std::path::PathBuf {
    app.path()
        .resource_dir()
        .unwrap_or_default()
        .join(mic_driver::BUNDLE_NAME)
}

/// Installs the Chat Mic driver that ships inside the app. macOS asks for the password, and
/// the audio server restarts. The device watcher then sees the new mic: it replaces the old
/// Chat Mic, becomes the default input if the defaults are on, and starts the engine.
#[tauri::command]
pub async fn install_mic_driver(app: AppHandle) -> Result<Overview, AppError> {
    let bundled = bundled_driver(&app);
    tauri::async_runtime::spawn_blocking(move || mic_driver::install(&bundled))
        .await
        .map_err(|e| mic_driver::MicDriverError::Failed(e.to_string()))??;
    Ok(overview(&app, split::status()))
}

/// Removes the Chat Mic driver. The watcher then puts the old Chat Mic back.
#[tauri::command]
pub async fn remove_mic_driver(app: AppHandle) -> Result<Overview, AppError> {
    tauri::async_runtime::spawn_blocking(mic_driver::remove)
        .await
        .map_err(|e| mic_driver::MicDriverError::Failed(e.to_string()))??;
    Ok(overview(&app, split::status()))
}

/// Runs the fader show to its end, then answers. Volumes really move while it runs.
#[tauri::command]
pub async fn run_show() -> Result<(), AppError> {
    tauri::async_runtime::spawn_blocking(show::run)
        .await
        .map_err(|e| AppError::Autostart(e.to_string()))??;
    Ok(())
}

/// Puts the desk to sleep, or wakes it.
#[tauri::command]
pub async fn set_asleep(app: AppHandle, asleep: bool) -> Result<Overview, AppError> {
    tauri::async_runtime::spawn_blocking(move || {
        if asleep {
            sleep::sleep()
        } else {
            sleep::wake()
        }
    })
    .await
    .map_err(|e| UtilityError::Refused(e.to_string()))??;
    tray::sync_sleep(&app);
    Ok(overview(&app, split::status()))
}

/// "No thanks" to a suggestion. It is not offered again.
#[tauri::command]
pub async fn dismiss_suggestion(
    app: AppHandle,
    settings: State<'_, AppSettings>,
    bundle_id: String,
) -> Result<Overview, AppError> {
    settings.update(|s| {
        if !s.dismissed_suggestions.contains(&bundle_id) {
            s.dismissed_suggestions.push(bundle_id);
        }
    })?;
    Ok(overview(&app, split::status()))
}

/// Lets the user pick an app that is not in the list, usually because it is not
/// running yet. Returns None when they cancel or pick something that is not an app.
#[tauri::command]
pub async fn pick_app(app: AppHandle) -> Option<AudioApp> {
    let picked = app
        .dialog()
        .file()
        .set_directory("/Applications")
        .add_filter("Apps", &["app"])
        .blocking_pick_file()?;
    let path = picked.into_path().ok()?;
    app.state::<Router>().app_at(&path)
}

/// The installed apps with these bundle IDs, icons included. Screenshot mode uses it to
/// show real icons on its made-up desk.
#[tauri::command]
pub async fn find_apps(app: AppHandle, bundle_ids: Vec<String>) -> Vec<AudioApp> {
    app.state::<Router>()
        .list_apps(&bundle_ids)
        .into_iter()
        .filter(|found| bundle_ids.contains(&found.bundle_id))
        .collect()
}

#[tauri::command]
pub async fn set_start_at_login(app: AppHandle, enabled: bool) -> Result<Overview, AppError> {
    let autolaunch = app.autolaunch();
    let result = if enabled {
        autolaunch.enable()
    } else {
        autolaunch.disable()
    };
    result.map_err(|e| AppError::Autostart(e.to_string()))?;
    Ok(overview(&app, split::status()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn known(bundle_id: &str, name: &str, running: bool) -> AudioApp {
        AudioApp {
            bundle_id: bundle_id.into(),
            name: name.into(),
            running,
            playing: false,
            using_mic: false,
            category: None,
            icon: Some("aGk=".into()),
        }
    }

    fn route(bundle_id: &str, name: &str, channel: &str) -> Route {
        Route {
            bundle_id: bundle_id.into(),
            name: name.into(),
            channel: channel.into(),
        }
    }

    #[test]
    fn an_unrouted_running_app_sits_on_system() {
        let rows = app_rows(
            &[],
            &[known("com.google.Chrome", "Google Chrome", true)],
            &[],
            Some(&[]),
        );
        assert_eq!(rows[0].channel, "System");
        assert!(rows[0].running && !rows[0].active);
    }

    #[test]
    fn a_routed_app_shows_its_channel_and_engine_state() {
        let routes = [route("com.spotify.client", "Spotify", "Music")];
        let states = [RuleState {
            bundle_id: "com.spotify.client".into(),
            active: true,
            error: None,
        }];
        let rows = app_rows(
            &routes,
            &[known("com.spotify.client", "Spotify", true)],
            &states,
            Some(&[]),
        );
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].channel, "Music");
        assert!(rows[0].active);
    }

    #[test]
    fn a_routed_app_that_cannot_be_found_keeps_a_row_so_it_can_be_removed() {
        let routes = [route("com.gone.app", "Gone", "Chat")];
        let rows = app_rows(&routes, &[], &[], Some(&[]));
        assert_eq!(rows[0].name, "Gone");
        assert!(!rows[0].running);
        assert_eq!(rows[0].icon, None);
    }

    #[test]
    fn rows_are_sorted_by_name_whatever_their_case() {
        let rows = app_rows(
            &[],
            &[known("b", "spotify", true), known("a", "Discord", true)],
            &[],
            Some(&[]),
        );
        assert_eq!(rows[0].name, "Discord");
    }

    #[test]
    fn a_known_app_on_system_gets_a_suggestion_until_it_is_routed_or_declined() {
        let discord = [known("com.hnc.Discord", "Discord", true)];
        let open = app_rows(&[], &discord, &[], Some(&[]));
        assert_eq!(open[0].suggestion.as_deref(), Some("Chat"));

        let routed = app_rows(
            &[route("com.hnc.Discord", "Discord", "Chat")],
            &discord,
            &[],
            Some(&[]),
        );
        assert_eq!(routed[0].suggestion, None);

        let declined = app_rows(&[], &discord, &[], Some(&["com.hnc.Discord".to_string()]));
        assert_eq!(declined[0].suggestion, None);

        // Suggestions switched off: the same as having declined every one.
        let off = app_rows(&[], &discord, &[], None);
        assert_eq!(off[0].suggestion, None);
    }
}
