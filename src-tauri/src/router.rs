//! Per-app routing. The audio work is done by `goxlr-route`, a small Swift
//! program bundled next to this one: the tap API it needs is Objective-C.
//! It runs while at least one app is routed or the Chat Mic driver is installed (it feeds
//! the driver's mic, and only while some app listens), and it exits by itself when its
//! stdin closes, so it cannot outlive this app.

use std::collections::HashMap;
use std::io::{BufRead, BufReader, Read, Write};
use std::path::PathBuf;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};

use crate::coreaudio::Direction;
use crate::settings::Route;
use crate::split::SPECS;

const ENGINE_NAME: &str = "goxlr-route";

/// A scan normally answers in a fraction of a second. Right after the audio server restarts,
/// CoreAudio can hang the scan for good, and every window update would wait behind it.
const SCAN_TIMEOUT: Duration = Duration::from_secs(5);

/// The engine waits half a second for a GoXLR that was just plugged in, then makes the routes.
const READY_TIMEOUT: Duration = Duration::from_secs(5);

/// An app as the engine reports it: one that uses sound, or one asked about by ID or path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AudioApp {
    pub bundle_id: String,
    pub name: String,
    #[serde(default)]
    pub running: bool,
    /// True while it is sending sound to a device right now.
    #[serde(default)]
    pub playing: bool,
    /// True while it has a microphone open.
    #[serde(default)]
    pub using_mic: bool,
    /// Its LSApplicationCategoryType, when it declares one.
    #[serde(default)]
    pub category: Option<String>,
    /// The app's own icon as a base64 PNG.
    #[serde(default)]
    pub icon: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Rule {
    pub bundle_id: String,
    pub left: u32,
    pub right: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RuleState {
    pub bundle_id: String,
    pub active: bool,
    pub error: Option<String>,
}

/// How loud one routed app is right now, 0 to 1.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Level {
    pub bundle_id: String,
    pub level: f32,
}

#[derive(Serialize)]
struct RulesMessage<'a> {
    rules: &'a [Rule],
}

#[derive(Serialize)]
struct MetersMessage {
    meters: bool,
}

#[derive(Serialize)]
struct OutputMessage<'a> {
    output: &'a str,
}

/// A line from the engine is one of these.
#[derive(Deserialize)]
#[serde(untagged)]
enum EngineMessage {
    State { rules: Vec<RuleState> },
    Levels { levels: Vec<Level> },
    Ready { ready: String },
}

pub enum Report {
    State(Vec<RuleState>),
    Levels(Vec<Level>),
    /// The routes wait on this device, so the Mac's output can move to it.
    Ready(String),
}

#[derive(Debug, thiserror::Error)]
pub enum RouterError {
    #[error("Could not start the audio engine at {path}: {source}")]
    Start {
        path: String,
        source: std::io::Error,
    },
    #[error("The audio engine stopped answering: {0}")]
    Send(std::io::Error),
}

/// Routes that name a real output other than System. System is where sound
/// goes anyway, so it needs no rule and costs nothing.
pub fn rules_from(routes: &[Route]) -> Vec<Rule> {
    routes
        .iter()
        .filter_map(|route| {
            let spec = SPECS.iter().find(|spec| {
                spec.direction == Direction::Output
                    && spec.label == route.channel
                    && spec.label != crate::split::DEFAULT_OUTPUT_LABEL
            })?;
            Some(Rule {
                bundle_id: route.bundle_id.clone(),
                left: spec.pair.0,
                right: spec.pair.1,
            })
        })
        .collect()
}

/// Runs `command` and returns what it printed, or None if it failed or did not finish within
/// `timeout`, in which case it is killed. Stdout is read while it runs, so a large answer
/// cannot fill the pipe and stall it.
fn output_within(mut command: Command, timeout: Duration) -> Option<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .ok()?;
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut bytes = Vec::new();
        let _ = stdout.read_to_end(&mut bytes);
        bytes
    });
    let deadline = Instant::now() + timeout;
    let finished = loop {
        match child.try_wait() {
            Ok(Some(_)) => break true,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(20)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                break false;
            }
        }
    };
    let bytes = reader.join().ok()?;
    finished.then_some(bytes)
}

/// Keeps the icons that came with `apps` and gives the cached ones to those that came without.
fn fill_icons(apps: Vec<AudioApp>, icons: &mut HashMap<String, String>) -> Vec<AudioApp> {
    apps.into_iter()
        .map(|mut app| {
            match &app.icon {
                Some(icon) => {
                    icons.insert(app.bundle_id.clone(), icon.clone());
                }
                None => app.icon = icons.get(&app.bundle_id).cloned(),
            }
            app
        })
        .collect()
}

pub fn parse_report(line: &str) -> Option<Report> {
    match serde_json::from_str::<EngineMessage>(line).ok()? {
        EngineMessage::State { rules } => Some(Report::State(rules)),
        EngineMessage::Levels { levels } => Some(Report::Levels(levels)),
        EngineMessage::Ready { ready } => Some(Report::Ready(ready)),
    }
}

struct Engine {
    child: Child,
    stdin: ChildStdin,
}

pub struct Router {
    engine_path: PathBuf,
    engine: Mutex<Option<Engine>>,
    /// Whether the last sync wanted an engine, to tell one that died from one not needed.
    needed: AtomicBool,
    states: Arc<Mutex<Vec<RuleState>>>,
    /// The device the engine last said it was ready for.
    ready: Arc<(Mutex<Option<String>>, Condvar)>,
    /// Whether anyone is looking. Remembered so an engine started later is told too.
    meters: Mutex<bool>,
    /// App icons by bundle ID. An icon is drawn once, not on every look at the running apps.
    icons: Mutex<HashMap<String, String>>,
}

impl Router {
    /// The engine is bundled beside this executable.
    pub fn beside_current_exe() -> Self {
        let engine_path = std::env::current_exe()
            .ok()
            .and_then(|exe| exe.parent().map(|dir| dir.join(ENGINE_NAME)))
            .unwrap_or_else(|| PathBuf::from(ENGINE_NAME));
        Self::at(engine_path)
    }

    /// For an engine somewhere else, which is how the tests reach the real one.
    pub fn at(engine_path: PathBuf) -> Self {
        Self {
            engine_path,
            engine: Mutex::new(None),
            needed: AtomicBool::new(false),
            states: Arc::new(Mutex::new(Vec::new())),
            ready: Arc::default(),
            meters: Mutex::new(false),
            icons: Mutex::new(HashMap::new()),
        }
    }

    /// Levels are only reported while the window is open.
    pub fn set_meters(&self, meters: bool) {
        if let Ok(mut wanted) = self.meters.lock() {
            *wanted = meters;
        }
        if let Ok(mut engine) = self.engine.lock() {
            if let Some(running) = engine.as_mut() {
                let _ = Self::send(&mut running.stdin, &MetersMessage { meters });
            }
        }
    }

    fn send(stdin: &mut ChildStdin, message: &impl Serialize) -> std::io::Result<()> {
        let mut line = serde_json::to_string(message).unwrap_or_default();
        line.push('\n');
        stdin.write_all(line.as_bytes())?;
        stdin.flush()
    }

    /// Call before the Mac's output moves to `uid`. Returns when the routes wait there, so no app
    /// is heard on the wrong fader first. Returns at once without an engine, and gives up on one
    /// that does not answer: sound on the wrong fader beats sound that never comes back.
    pub fn prepare_output(&self, uid: &str) {
        let (ready, answered) = &*self.ready;
        if let Ok(mut ready) = ready.lock() {
            *ready = None;
        }
        let sent = self.engine.lock().is_ok_and(|mut engine| {
            engine.as_mut().is_some_and(|running| {
                Self::send(&mut running.stdin, &OutputMessage { output: uid }).is_ok()
            })
        });
        if !sent {
            return;
        }
        if let Ok(ready) = ready.lock() {
            let _ = answered
                .wait_timeout_while(ready, READY_TIMEOUT, |ready| ready.as_deref() != Some(uid));
        }
    }

    pub fn states(&self) -> Vec<RuleState> {
        self.states.lock().map(|s| s.clone()).unwrap_or_default()
    }

    /// Asks a short-lived engine which running apps use sound. `wanted` are
    /// bundle IDs to include whether or not they are running: the routed apps.
    pub fn list_apps(&self, wanted: &[String]) -> Vec<AudioApp> {
        // The icon cache is not held while the scan runs, so a slow scan blocks nothing else.
        let known: Vec<String> = self
            .icons
            .lock()
            .map(|icons| icons.keys().cloned().collect())
            .unwrap_or_default();
        let mut command = Command::new(&self.engine_path);
        command.arg("apps");
        if !known.is_empty() {
            command.arg("--no-icon").arg(known.join(","));
        }
        command.args(wanted);
        let apps: Vec<AudioApp> = output_within(command, SCAN_TIMEOUT)
            .and_then(|stdout| serde_json::from_slice(&stdout).ok())
            .unwrap_or_default();
        match self.icons.lock() {
            Ok(mut icons) => fill_icons(apps, &mut icons),
            Err(_) => apps,
        }
    }

    /// Describes the app bundle at `path`, or None when it is not an app.
    pub fn app_at(&self, path: &std::path::Path) -> Option<AudioApp> {
        let mut command = Command::new(&self.engine_path);
        command.arg("info").arg(path);
        let stdout = output_within(command, SCAN_TIMEOUT)?;
        serde_json::from_slice(&stdout).ok()
    }

    /// Makes the running engine match `rules`: started when there are some or `feed_mic` is
    /// set, stopped otherwise. `on_report` runs whenever the engine reports.
    pub fn sync(
        &self,
        rules: &[Rule],
        feed_mic: bool,
        on_report: impl Fn(Option<Vec<Level>>) + Send + 'static,
    ) -> Result<(), RouterError> {
        let Ok(mut engine) = self.engine.lock() else {
            return Ok(());
        };
        let needed = !rules.is_empty() || feed_mic;
        self.needed.store(needed, Ordering::Relaxed);
        if !needed {
            Self::shut_down(engine.take());
            if let Ok(mut states) = self.states.lock() {
                states.clear();
            }
            return Ok(());
        }

        let exited = engine
            .as_mut()
            .is_some_and(|e| !matches!(e.child.try_wait(), Ok(None)));
        if exited {
            Self::shut_down(engine.take());
        }
        let fresh = engine.is_none();
        if fresh {
            *engine = Some(self.start(on_report)?);
        }
        if let Some(running) = engine.as_mut() {
            Self::send(&mut running.stdin, &RulesMessage { rules }).map_err(RouterError::Send)?;
            let meters = self.meters.lock().map(|m| *m).unwrap_or(false);
            if fresh && meters {
                Self::send(&mut running.stdin, &MetersMessage { meters })
                    .map_err(RouterError::Send)?;
            }
        }
        Ok(())
    }

    /// True when there is work for the engine and it is not running. The next `sync` starts it.
    pub fn has_died(&self) -> bool {
        let Ok(mut engine) = self.engine.lock() else {
            return false;
        };
        self.needed.load(Ordering::Relaxed)
            && !engine
                .as_mut()
                .is_some_and(|e| matches!(e.child.try_wait(), Ok(None)))
    }

    pub fn stop(&self) {
        self.needed.store(false, Ordering::Relaxed);
        if let Ok(mut engine) = self.engine.lock() {
            Self::shut_down(engine.take());
        }
    }

    /// `on_report` gets the levels for a meter line, and None when the state changed.
    fn start(
        &self,
        on_report: impl Fn(Option<Vec<Level>>) + Send + 'static,
    ) -> Result<Engine, RouterError> {
        let mut child = Command::new(&self.engine_path)
            .arg("run")
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .map_err(|source| RouterError::Start {
                path: self.engine_path.display().to_string(),
                source,
            })?;
        let (Some(stdin), Some(stdout)) = (child.stdin.take(), child.stdout.take()) else {
            let _ = child.kill();
            return Err(RouterError::Send(std::io::Error::other(
                "no pipe to the engine",
            )));
        };

        let states = Arc::clone(&self.states);
        let ready = Arc::clone(&self.ready);
        std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines().map_while(Result::ok) {
                match parse_report(&line) {
                    Some(Report::State(reported)) => {
                        if let Ok(mut states) = states.lock() {
                            *states = reported;
                        }
                        on_report(None);
                    }
                    Some(Report::Levels(levels)) => on_report(Some(levels)),
                    Some(Report::Ready(uid)) => {
                        if let Ok(mut device) = ready.0.lock() {
                            *device = Some(uid);
                        }
                        ready.1.notify_all();
                    }
                    None => {}
                }
            }
        });
        Ok(Engine { child, stdin })
    }

    /// Closing stdin is the engine's cue to un-mute every app and exit.
    fn shut_down(engine: Option<Engine>) {
        if let Some(Engine { mut child, stdin }) = engine {
            drop(stdin);
            std::thread::spawn(move || {
                let _ = child.wait();
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_scan_that_answers_gives_its_output() {
        let mut command = Command::new("/bin/echo");
        command.arg("[]");
        assert_eq!(output_within(command, SCAN_TIMEOUT), Some(b"[]\n".to_vec()));
    }

    #[test]
    fn a_scan_that_hangs_is_stopped() {
        let mut command = Command::new("/bin/sleep");
        command.arg("30");
        let started = Instant::now();
        assert_eq!(output_within(command, Duration::from_millis(200)), None);
        assert!(started.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn a_large_answer_does_not_stall_the_scan() {
        let mut command = Command::new("/bin/sh");
        command.args(["-c", "head -c 1000000 /dev/zero"]);
        let bytes = output_within(command, SCAN_TIMEOUT).expect("finished");
        assert_eq!(bytes.len(), 1_000_000);
    }

    fn route(bundle_id: &str, channel: &str) -> Route {
        Route {
            bundle_id: bundle_id.into(),
            name: bundle_id.into(),
            channel: channel.into(),
        }
    }

    #[test]
    fn a_ready_line_names_the_device() {
        assert!(matches!(
            parse_report(r#"{"ready":"goxlr-fix::Aggregate::System"}"#),
            Some(Report::Ready(uid)) if uid == "goxlr-fix::Aggregate::System"
        ));
    }

    #[test]
    fn a_move_without_an_engine_waits_for_nothing() {
        let started = Instant::now();
        Router::at("/not/an/engine".into()).prepare_output("goxlr-fix::Aggregate::System");
        assert!(started.elapsed() < READY_TIMEOUT / 2);
    }

    #[test]
    fn an_engine_that_is_needed_and_not_there_has_died() {
        let router = Router::at("/not/an/engine".into());
        assert!(!router.has_died());
        assert!(router.sync(&[], true, |_| {}).is_err());
        assert!(router.has_died());
        router.sync(&[], false, |_| {}).unwrap();
        assert!(!router.has_died());
    }

    #[test]
    fn a_route_becomes_the_channel_pair_of_its_output() {
        let rules = rules_from(&[
            route("com.spotify.client", "Music"),
            route("com.hnc.Discord", "Chat"),
        ]);
        assert_eq!(
            rules,
            [
                Rule {
                    bundle_id: "com.spotify.client".into(),
                    left: 7,
                    right: 8
                },
                Rule {
                    bundle_id: "com.hnc.Discord".into(),
                    left: 5,
                    right: 6
                },
            ]
        );
    }

    #[test]
    fn system_inputs_and_unknown_names_need_no_rule() {
        let routes = [
            route("a", "System"),
            route("b", "Chat Mic"),
            route("c", "Nonsense"),
        ];
        assert!(rules_from(&routes).is_empty());
    }

    #[test]
    fn reads_the_engines_state_line() {
        let line = r#"{"rules":[{"bundleId":"com.spotify.client","active":true},{"bundleId":"x","active":false,"error":"The GoXLR is not connected."}]}"#;
        let Some(Report::State(states)) = parse_report(line) else {
            panic!("not read as state");
        };
        assert!(states[0].active);
        assert_eq!(states[0].error, None);
        assert_eq!(
            states[1].error.as_deref(),
            Some("The GoXLR is not connected.")
        );
    }

    #[test]
    fn reads_an_app_with_and_without_the_optional_fields() {
        let full: AudioApp = serde_json::from_str(
            r#"{"bundleId":"com.hnc.Discord","name":"Discord","running":false,"icon":"aGk="}"#,
        )
        .unwrap();
        assert_eq!(full.icon.as_deref(), Some("aGk="));
        let bare: AudioApp = serde_json::from_str(r#"{"bundleId":"x","name":"X"}"#).unwrap();
        assert!(!bare.running);
        assert_eq!(bare.icon, None);
    }

    #[test]
    fn reads_the_engines_meter_line() {
        let line = r#"{"levels":[{"bundleId":"com.spotify.client","level":0.42}]}"#;
        let Some(Report::Levels(levels)) = parse_report(line) else {
            panic!("not read as levels");
        };
        assert_eq!(levels[0].bundle_id, "com.spotify.client");
        assert!((levels[0].level - 0.42).abs() < f32::EPSILON);
    }

    #[test]
    fn an_icon_is_kept_once_and_handed_back_later() {
        let mut icons = HashMap::new();
        let with_icon: AudioApp =
            serde_json::from_str(r#"{"bundleId":"a","name":"A","icon":"aGk="}"#).unwrap();
        let without: AudioApp = serde_json::from_str(r#"{"bundleId":"a","name":"A"}"#).unwrap();
        let stranger: AudioApp = serde_json::from_str(r#"{"bundleId":"b","name":"B"}"#).unwrap();
        fill_icons(vec![with_icon], &mut icons);
        let later = fill_icons(vec![without, stranger], &mut icons);
        assert_eq!(later[0].icon.as_deref(), Some("aGk="));
        assert_eq!(later[1].icon, None);
    }

    #[test]
    fn ignores_lines_that_are_neither() {
        assert!(parse_report("warning: something from a framework").is_none());
    }

    #[test]
    fn rules_are_sent_in_the_shape_the_engine_reads() {
        let rules = [Rule {
            bundle_id: "com.spotify.client".into(),
            left: 7,
            right: 8,
        }];
        assert_eq!(
            serde_json::to_string(&RulesMessage { rules: &rules }).unwrap(),
            r#"{"rules":[{"bundleId":"com.spotify.client","left":7,"right":8}]}"#
        );
    }
}
