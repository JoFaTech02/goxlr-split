//! Talks to the GoXLR Utility, which serves the mixer's state as JSON on localhost
//! and takes commands the same way. Used to show the user's own fader names, mutes
//! and levels, to set what others on a call hear besides the mic, and to run
//! the fader show and to put the desk to sleep. The faders and the routing table themselves stay the Utility's job.
//! When it is not running the window simply shows less.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::unix::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The mixer itself: faders, mutes and the routing table live there, not here.
pub const APP_NAME: &str = "GoXLR Utility";
/// The part of it that talks to the mixer. It runs with or without the Utility's window.
const DAEMON: &str = "goxlr-daemon";
const BUNDLE_ID: &str = "com.github.goxlr-on-linux.goxlr-utility";
const DOWNLOAD_PAGE: &str = "https://github.com/GoXLR-on-Linux/goxlr-utility/releases/latest";
/// How long it gets to come up and find the mixer before the window says something is wrong.
const START_TIMEOUT: Duration = Duration::from_secs(15);
const UTILITY_ADDRESS: &str = "localhost:14564";
const REQUEST: &[u8] = b"GET /api/get-devices HTTP/1.0\r\nHost: localhost\r\n\r\n";
const COMMAND_PATH: &str = "/api/command";
const COMMAND_OK: &str = "\"Ok\"";
const TIMEOUT: Duration = Duration::from_millis(400);
/// A command answers once it is done. Loading a whole profile took 0.47 s on a GoXLR Full.
const COMMAND_TIMEOUT: Duration = Duration::from_secs(3);
const FULL_VOLUME: f64 = 255.0;

/// One of the GoXLR's output channels, as the mixer currently has it set up.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MixerChannel {
    /// System, Game, Chat, Music or Sample: the same names as the split outputs.
    pub channel: String,
    /// A, B, C or D when a physical fader controls this channel.
    pub fader: Option<String>,
    /// What the user wrote on that fader's display.
    pub fader_name: Option<String>,
    pub muted: bool,
    /// 0 to 100.
    pub volume: u8,
}

/// Where a channel sits on the desk: what is worth remembering once the Utility is closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FaderPlace {
    pub channel: String,
    pub fader: String,
    pub name: Option<String>,
}

pub fn fader_places(mixer: &[MixerChannel]) -> Vec<FaderPlace> {
    mixer
        .iter()
        .filter_map(|c| {
            Some(FaderPlace {
                channel: c.channel.clone(),
                fader: c.fader.clone()?,
                name: c.fader_name.clone(),
            })
        })
        .collect()
}

/// The channels as last known. Mutes and volumes are not guessed at: they may have moved since.
pub fn remembered_channels(channels: &[&str], places: &[FaderPlace]) -> Vec<MixerChannel> {
    channels
        .iter()
        .map(|&channel| {
            let place = places.iter().find(|p| p.channel == channel);
            MixerChannel {
                channel: channel.to_string(),
                fader: place.map(|p| p.fader.clone()),
                fader_name: place.and_then(|p| p.name.clone()),
                muted: false,
                volume: 0,
            }
        })
        .collect()
}

/// How the Utility is doing, as far as the window has something to say about it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum UtilityState {
    /// It answers and sees the mixer.
    Ready,
    Starting,
    /// It had the mixer and is about to have it again, as after a plug-in. Nothing to tell.
    Reconnecting,
    /// It runs, but has not found the mixer in good time.
    NoMixer,
    /// This app started it, and it is not there.
    StartFailed,
    Closed,
    NotInstalled,
}

#[derive(Debug, Clone, Copy)]
enum Seen {
    Mixer,
    NoMixer,
    /// The process is there, but does not answer.
    Silent,
    NotRunning,
    NotInstalled,
}

/// What came before: one look cannot tell a Utility on its way up from one on its way out.
struct Watch {
    coming_up_since: Option<Instant>,
    /// This app asked it to start, so for a while there may be no process to see yet.
    asked: bool,
    was_ready: bool,
}

static WATCH: Mutex<Watch> = Mutex::new(Watch::new());

impl Watch {
    const fn new() -> Self {
        Self {
            coming_up_since: None,
            asked: false,
            was_ready: false,
        }
    }

    fn ask(&mut self, now: Instant) {
        *self = Self {
            coming_up_since: Some(now),
            asked: true,
            was_ready: false,
        };
    }

    fn judge(&mut self, seen: Seen, now: Instant) -> UtilityState {
        let in_time = |since: Instant| now.duration_since(since) < START_TIMEOUT;
        match seen {
            Seen::Mixer => {
                *self = Self {
                    was_ready: true,
                    ..Self::new()
                };
                UtilityState::Ready
            }
            Seen::Silent if self.was_ready => UtilityState::Closed,
            Seen::NoMixer | Seen::Silent => {
                if !in_time(*self.coming_up_since.get_or_insert(now)) {
                    UtilityState::NoMixer
                } else if self.was_ready {
                    UtilityState::Reconnecting
                } else {
                    UtilityState::Starting
                }
            }
            Seen::NotRunning if self.asked && self.coming_up_since.is_some_and(in_time) => {
                UtilityState::Starting
            }
            // Until it is tried again: falling back to closed would hide that it failed.
            Seen::NotRunning if self.asked => UtilityState::StartFailed,
            Seen::NotRunning => {
                *self = Self::new();
                UtilityState::Closed
            }
            Seen::NotInstalled => {
                *self = Self::new();
                UtilityState::NotInstalled
            }
        }
    }

    /// The start this app asked for is over, with nothing running. No need to wait out the time.
    fn start_ended(&mut self) {
        if self.asked {
            self.coming_up_since = None;
        }
    }

    /// Without the GoXLR no Utility can see a mixer, so the clock starts over at the plug-in.
    fn unplugged(&mut self) -> UtilityState {
        self.coming_up_since = None;
        self.asked = false;
        UtilityState::Reconnecting
    }
}

fn watch() -> MutexGuard<'static, Watch> {
    WATCH.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The channels when the Utility has them, and how it is doing.
pub fn look(channels: &[&str], goxlr: bool) -> (Option<Vec<MixerChannel>>, UtilityState) {
    let body = fetch();
    let mixer = body.as_deref().and_then(|body| parse(body, channels));
    if !goxlr {
        return (mixer, watch().unplugged());
    }
    let seen = if mixer.is_some() {
        Seen::Mixer
    } else if body.is_some() {
        Seen::NoMixer
    } else if is_running() {
        Seen::Silent
    } else if installed_app().is_some() {
        Seen::NotRunning
    } else {
        Seen::NotInstalled
    };
    (mixer, watch().judge(seen, Instant::now()))
}

fn is_running() -> bool {
    Command::new("pgrep")
        .args(["-x", DAEMON])
        .stdout(Stdio::null())
        .status()
        .is_ok_and(|status| status.success())
}

/// The Utility's app: where its installer puts it, or the copy Spotlight knows when somebody moved it.
fn installed_app() -> Option<PathBuf> {
    let usual = Path::new("/Applications").join(format!("{APP_NAME}.app"));
    if usual.exists() {
        return Some(usual);
    }
    let found = Command::new("mdfind")
        .arg(format!("kMDItemCFBundleIdentifier == '{BUNDLE_ID}'"))
        .output()
        .ok()?;
    let paths = String::from_utf8(found.stdout).ok()?;
    paths.lines().next().map(PathBuf::from)
}

/// From here on it counts as starting, also in the moment before there is a process to see.
pub fn expect_start() {
    watch().ask(Instant::now());
}

/// Starts the Utility without its window, the way its own login item does: the daemon alone, which
/// brings its menu bar icon. Opening the app would always bring the window up too.
pub fn start_in_background() {
    expect_start();
    if is_running() {
        return;
    }
    let started = installed_app().and_then(|app| {
        Command::new(app.join("Contents/MacOS").join(DAEMON))
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            // A group of its own, so it stays when this app quits.
            .process_group(0)
            .spawn()
            .ok()
    });
    let Some(mut daemon) = started else {
        watch().start_ended();
        return;
    };
    // Collected when it quits. Left alone it would go on looking like it runs.
    std::thread::spawn(move || {
        let _ = daemon.wait();
        watch().start_ended();
    });
}

/// Its download page, in the browser.
pub fn open_download_page() -> Result<(), UtilityError> {
    let opened = Command::new("open").arg(DOWNLOAD_PAGE).status();
    if opened.is_ok_and(|status| status.success()) {
        Ok(())
    } else {
        Err(UtilityError::NoBrowser)
    }
}

#[derive(Debug, thiserror::Error)]
pub enum UtilityError {
    #[error("The GoXLR Utility is not answering. Open it and try again.")]
    NotRunning,
    #[error("Could not open the download page in the browser.")]
    NoBrowser,
    #[error("The GoXLR Utility said no: {0}")]
    Refused(String),
    #[error("The GoXLR Utility has no profile named Sleep. Make one there with every light off.")]
    NoSleepProfile,
    #[error("Wake the desk first.")]
    Asleep,
    #[error("Wait for the fader show to end.")]
    ShowRunning,
}

/// A physical fader: what it controls now, and how it is lit.
#[derive(Debug, Clone, PartialEq)]
pub struct FaderState {
    /// A, B, C or D.
    pub letter: String,
    pub channel: String,
    /// 0 to 255, the Utility's own scale.
    pub volume: u8,
    pub colour_top: String,
    pub colour_bottom: String,
    /// Unmuted, MutedToX or MutedToAll.
    pub mute_state: String,
}

/// The parts of the mixer's state this app changes, so they can be put back.
#[derive(Debug, Clone, PartialEq)]
pub struct Desk {
    pub serial: String,
    /// The loaded profile's name, for reloading its lighting.
    pub profile: String,
    pub faders: Vec<FaderState>,
    /// Which sources feed the Chat Mic, as (source, on).
    pub chat_mic: Vec<(String, bool)>,
    /// Every profile saved in the Utility, by name.
    pub profiles: Vec<String>,
}

pub const MUTED_TO_ALL: &str = "MutedToAll";
pub const UNMUTED: &str = "Unmuted";
/// The routing table's name for the Chat Mic: what Discord and other call apps hear.
pub const CHAT_MIC: &str = "ChatMic";
/// What the Chat Mic carries for the voice itself.
const MIC_SOURCES: [&str; 2] = ["Microphone", "Samples"];
/// What can be added to it from the window: the sound of the Mac's own channels.
pub const FRIEND_SOURCES: [&str; 4] = ["Music", "Chat", "System", "Game"];

/// True: remembered as the profile to start with.
fn load_profile_command(profile: &str) -> Value {
    serde_json::json!({ "LoadProfile": [profile, true] })
}

impl Desk {
    /// What the Chat Mic carries besides the mic: what a friend on a call hears on top of the voice.
    pub fn chat_mic_extras(&self) -> Vec<String> {
        self.chat_mic
            .iter()
            .filter(|(source, on)| *on && !MIC_SOURCES.contains(&source.as_str()))
            .map(|(source, _)| source.clone())
            .collect()
    }
}

pub fn desk() -> Result<Desk, UtilityError> {
    fetch()
        .and_then(|body| parse_desk(&body))
        .ok_or(UtilityError::NotRunning)
}

/// One connection kept open for a burst of commands. Opening a fresh one each
/// time costs about a third more, which a show at a dozen frames a second feels.
pub struct Connection {
    stream: BufReader<TcpStream>,
    serial: String,
}

impl Connection {
    pub fn open(serial: &str) -> Result<Self, UtilityError> {
        let stream = connect().ok_or(UtilityError::NotRunning)?;
        stream
            .set_read_timeout(Some(COMMAND_TIMEOUT))
            .map_err(|_| UtilityError::NotRunning)?;
        Ok(Self {
            stream: BufReader::new(stream),
            serial: serial.to_string(),
        })
    }

    pub fn set_volume_raw(&mut self, channel: &str, volume: u8) -> Result<(), UtilityError> {
        self.command(serde_json::json!({ "SetVolume": [channel, volume] }))
    }

    pub fn set_fader_colours(
        &mut self,
        fader: &str,
        top: &str,
        bottom: &str,
    ) -> Result<(), UtilityError> {
        self.command(serde_json::json!({ "SetFaderColours": [fader, top, bottom] }))
    }

    pub fn set_fader_mute(&mut self, fader: &str, state: &str) -> Result<(), UtilityError> {
        self.command(serde_json::json!({ "SetFaderMuteState": [fader, state] }))
    }

    /// Routes `source` into the Chat Mic, or takes it out: what friends on a call hear.
    pub fn set_chat_mic_source(&mut self, source: &str, on: bool) -> Result<(), UtilityError> {
        self.command(serde_json::json!({ "SetRouter": [source, CHAT_MIC, on] }))
    }

    /// Writes the loaded profile to disk, as the Utility's own Save button does. Without it a
    /// routing change lives only until the Utility restarts.
    pub fn save_profile(&mut self) -> Result<(), UtilityError> {
        self.command(serde_json::json!({ "SaveProfile": [] }))
    }

    /// Loads a saved profile whole, as picking it in the Utility does. The Utility also
    /// starts with it from then on, and loads it when the GoXLR is plugged in.
    pub fn load_profile(&mut self, profile: &str) -> Result<(), UtilityError> {
        self.command(load_profile_command(profile))
    }

    /// Puts the lighting back to what the saved profile says.
    pub fn load_profile_colours(&mut self, profile: &str) -> Result<(), UtilityError> {
        self.command(serde_json::json!({ "LoadProfileColours": profile }))
    }

    fn command(&mut self, command: Value) -> Result<(), UtilityError> {
        let body = serde_json::json!({ "Command": [self.serial, command] }).to_string();
        let request = format!(
            "POST {COMMAND_PATH} HTTP/1.1\r\nHost: localhost\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            body.len()
        );
        self.stream
            .get_mut()
            .write_all(request.as_bytes())
            .map_err(|_| UtilityError::NotRunning)?;
        let answer = self.read_response().ok_or(UtilityError::NotRunning)?;
        if answer.trim() == COMMAND_OK {
            Ok(())
        } else {
            Err(UtilityError::Refused(answer.trim().to_string()))
        }
    }

    /// Reads one HTTP/1.1 response off the open connection: headers, then Content-Length bytes.
    fn read_response(&mut self) -> Option<String> {
        let mut length = 0usize;
        loop {
            let mut line = String::new();
            if self.stream.read_line(&mut line).ok()? == 0 {
                return None;
            }
            let line = line.trim_end();
            if line.is_empty() {
                break;
            }
            if let Some((name, value)) = line.split_once(':') {
                if name.eq_ignore_ascii_case("content-length") {
                    length = value.trim().parse().ok()?;
                }
            }
        }
        let mut body = vec![0u8; length];
        self.stream.read_exact(&mut body).ok()?;
        String::from_utf8(body).ok()
    }
}

pub fn to_raw(percent: u8) -> u8 {
    (f64::from(percent.min(100)) / 100.0 * FULL_VOLUME).round() as u8
}

fn connect() -> Option<TcpStream> {
    // The Utility may listen on either the IPv4 or the IPv6 loopback.
    let stream = UTILITY_ADDRESS
        .to_socket_addrs()
        .ok()?
        .find_map(|address| TcpStream::connect_timeout(&address, TIMEOUT).ok())?;
    stream.set_read_timeout(Some(TIMEOUT)).ok()?;
    stream.set_write_timeout(Some(TIMEOUT)).ok()?;
    Some(stream)
}

/// HTTP/1.0 keeps the body plain: no chunking to undo.
fn exchange(request: &[u8]) -> Option<String> {
    let mut stream = connect()?;
    stream.write_all(request).ok()?;
    let mut response = String::new();
    stream.read_to_string(&mut response).ok()?;
    response
        .split_once("\r\n\r\n")
        .map(|(_, body)| body.to_string())
}

fn fetch() -> Option<String> {
    exchange(REQUEST)
}

pub fn parse_desk(body: &str) -> Option<Desk> {
    let json: Value = serde_json::from_str(body).ok()?;
    let (serial, mixer) = json.get("mixers")?.as_object()?.iter().next()?;
    let volumes = mixer.get("levels")?.get("volumes")?;
    let lighting = mixer.pointer("/lighting/faders")?;
    let mut faders: Vec<FaderState> = mixer
        .get("fader_status")?
        .as_object()?
        .iter()
        .filter_map(|(letter, fader)| {
            let channel = fader.get("channel")?.as_str()?;
            let colour = |key: &str| {
                lighting
                    .pointer(&format!("/{letter}/colours/{key}"))
                    .and_then(Value::as_str)
                    .map(str::to_string)
            };
            Some(FaderState {
                letter: letter.clone(),
                channel: channel.to_string(),
                volume: volumes.get(channel)?.as_u64()?.min(255) as u8,
                colour_top: colour("colour_one")?,
                colour_bottom: colour("colour_two")?,
                mute_state: fader.get("mute_state")?.as_str()?.to_string(),
            })
        })
        .collect();
    faders.sort_by(|a, b| a.letter.cmp(&b.letter));
    let chat_mic = mixer
        .get("router")?
        .as_object()?
        .iter()
        .filter_map(|(source, outputs)| Some((source.clone(), outputs.get(CHAT_MIC)?.as_bool()?)))
        .collect();
    let profiles = json
        .pointer("/files/profiles")
        .and_then(Value::as_array)
        .map(|names| {
            names
                .iter()
                .filter_map(Value::as_str)
                .map(str::to_string)
                .collect()
        })
        .unwrap_or_default();
    Some(Desk {
        serial: serial.clone(),
        profile: mixer.get("profile_name")?.as_str()?.to_string(),
        faders,
        chat_mic,
        profiles,
    })
}

pub fn parse(body: &str, channels: &[&str]) -> Option<Vec<MixerChannel>> {
    let json: Value = serde_json::from_str(body).ok()?;
    let mixer = json.get("mixers")?.as_object()?.values().next()?;
    let faders = mixer.get("fader_status")?.as_object()?;
    let volumes = mixer.get("levels")?.get("volumes")?;

    Some(
        channels
            .iter()
            .map(|&channel| {
                let fader = faders
                    .iter()
                    .find(|(_, f)| f.get("channel").and_then(Value::as_str) == Some(channel));
                let text = |value: Option<&Value>| {
                    value
                        .and_then(Value::as_str)
                        .filter(|s| !s.is_empty())
                        .map(str::to_string)
                };
                let volume = volumes.get(channel).and_then(Value::as_f64).unwrap_or(0.0);
                MixerChannel {
                    channel: channel.to_string(),
                    fader: fader.map(|(letter, _)| letter.clone()),
                    fader_name: fader.and_then(|(_, f)| text(f.pointer("/scribble/bottom_text"))),
                    // Any state but Unmuted silences it somewhere; a channel with no fader cannot be muted here.
                    muted: fader.is_some_and(|(_, f)| {
                        f.get("mute_state").and_then(Value::as_str) != Some("Unmuted")
                    }),
                    volume: (volume / FULL_VOLUME * 100.0).round().clamp(0.0, 100.0) as u8,
                }
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    const BODY: &str = r#"{"mixers":{"S000000000XXX":{
        "fader_status":{
            "A":{"channel":"Mic","scribble":{"bottom_text":"Mic"},"mute_state":"MutedToX"},
            "B":{"channel":"Music","scribble":{"bottom_text":"Spotify"},"mute_state":"Unmuted"},
            "C":{"channel":"Chat","scribble":{"bottom_text":"Discord"},"mute_state":"MutedToAll"},
            "D":{"channel":"System","scribble":null,"mute_state":"Unmuted"}},
        "levels":{"volumes":{"System":149,"Game":128,"Chat":187,"Sample":255,"Music":0}}}}}"#;

    #[test]
    fn a_loaded_profile_is_the_one_the_utility_starts_with() {
        assert_eq!(
            load_profile_command("Sleep"),
            serde_json::json!({ "LoadProfile": ["Sleep", true] })
        );
    }

    #[test]
    fn reads_the_fader_letter_name_mute_and_volume() {
        let channels = parse(BODY, &["Music", "Chat"]).unwrap();
        assert_eq!(channels[0].fader.as_deref(), Some("B"));
        assert_eq!(channels[0].fader_name.as_deref(), Some("Spotify"));
        assert!(!channels[0].muted);
        assert_eq!(channels[0].volume, 0);
        assert!(channels[1].muted);
        assert_eq!(channels[1].volume, 73);
    }

    #[test]
    fn a_closed_utility_leaves_the_faders_where_they_were() {
        let channels = ["Music", "Sample"];
        let places = fader_places(&parse(BODY, &channels).unwrap());
        assert_eq!(places.len(), 1);

        let kept = remembered_channels(&channels, &places);
        assert_eq!(kept[0].fader.as_deref(), Some("B"));
        assert_eq!(kept[0].fader_name.as_deref(), Some("Spotify"));
        assert_eq!(kept[1].fader, None);
    }

    #[test]
    fn a_utility_this_app_started_is_starting_until_it_takes_too_long() {
        let start = Instant::now();
        let late = start + START_TIMEOUT;
        let mut watch = Watch::new();
        watch.ask(start);
        assert_eq!(watch.judge(Seen::NotRunning, start), UtilityState::Starting);
        assert_eq!(watch.judge(Seen::Silent, start), UtilityState::Starting);
        assert_eq!(watch.judge(Seen::NoMixer, late), UtilityState::NoMixer);
        assert_eq!(watch.judge(Seen::Mixer, late), UtilityState::Ready);
    }

    #[test]
    fn a_start_that_came_to_nothing_says_so() {
        let start = Instant::now();
        let mut watch = Watch::new();
        watch.ask(start);
        let late = start + START_TIMEOUT;
        assert_eq!(
            watch.judge(Seen::NotRunning, late),
            UtilityState::StartFailed
        );
        // And goes on saying so, until the next try.
        assert_eq!(
            watch.judge(Seen::NotRunning, late),
            UtilityState::StartFailed
        );
        watch.ask(late);
        assert_eq!(watch.judge(Seen::NotRunning, late), UtilityState::Starting);
    }

    #[test]
    fn a_utility_that_quits_while_starting_has_failed_at_once() {
        let now = Instant::now();
        let mut watch = Watch::new();
        watch.ask(now);
        watch.start_ended();
        assert_eq!(
            watch.judge(Seen::NotRunning, now),
            UtilityState::StartFailed
        );
    }

    #[test]
    fn a_utility_that_quits_is_closed_and_never_starting() {
        let now = Instant::now();
        let mut watch = Watch::new();
        watch.judge(Seen::Mixer, now);
        assert_eq!(watch.judge(Seen::Silent, now), UtilityState::Closed);
        assert_eq!(watch.judge(Seen::NotRunning, now), UtilityState::Closed);
    }

    #[test]
    fn a_plug_in_gives_the_utility_time_to_find_the_mixer_again() {
        let now = Instant::now();
        let mut watch = Watch::new();
        watch.judge(Seen::Mixer, now);
        watch.unplugged();
        let back = now + START_TIMEOUT * 10;
        assert_eq!(watch.judge(Seen::NoMixer, back), UtilityState::Reconnecting);
        assert_eq!(
            watch.judge(Seen::NoMixer, back + START_TIMEOUT),
            UtilityState::NoMixer
        );
    }

    #[test]
    fn a_mute_is_not_remembered() {
        let places = fader_places(&parse(BODY, &["Chat"]).unwrap());
        assert!(!remembered_channels(&["Chat"], &places)[0].muted);
    }

    #[test]
    fn a_channel_without_a_fader_has_a_volume_but_no_fader() {
        let sample = &parse(BODY, &["Sample"]).unwrap()[0];
        assert_eq!(sample.fader, None);
        assert!(!sample.muted);
        assert_eq!(sample.volume, 100);
    }

    #[test]
    fn a_fader_with_no_display_text_has_no_name() {
        let system = &parse(BODY, &["System"]).unwrap()[0];
        assert_eq!(system.fader.as_deref(), Some("D"));
        assert_eq!(system.fader_name, None);
    }

    #[test]
    fn reads_the_desk_a_show_has_to_put_back() {
        let body = r#"{"files":{"profiles":["JoFaTech","Sleep"]},"mixers":{"S1":{
            "profile_name":"JoFaTech",
            "router":{"Microphone":{"BroadcastMix":true,"ChatMic":true},"Music":{"BroadcastMix":false,"ChatMic":true}},
            "fader_status":{
                "B":{"channel":"Music","mute_state":"MutedToX"},
                "A":{"channel":"Mic","mute_state":"Unmuted"}},
            "levels":{"volumes":{"Mic":255,"Music":169}},
            "lighting":{"faders":{
                "A":{"style":"GradientMeter","colours":{"colour_one":"B400FF","colour_two":"003FFA"}},
                "B":{"style":"GradientMeter","colours":{"colour_one":"00FF00","colour_two":"0000FF"}}}}}}}"#;
        let desk = parse_desk(body).unwrap();
        assert_eq!(desk.serial, "S1");
        assert_eq!(desk.faders[0].letter, "A");
        assert_eq!(desk.faders[1].channel, "Music");
        assert_eq!(desk.faders[1].volume, 169);
        assert_eq!(desk.faders[1].colour_top, "00FF00");
        assert_eq!(desk.faders[1].mute_state, "MutedToX");
        assert_eq!(desk.profile, "JoFaTech");
        assert!(desk.chat_mic.contains(&("Music".to_string(), true)));
        assert_eq!(desk.chat_mic_extras(), ["Music"]);
        assert_eq!(desk.profiles, ["JoFaTech", "Sleep"]);
    }

    #[test]
    fn anything_that_is_not_the_utilitys_json_is_none() {
        assert_eq!(parse("<html>nope</html>", &["System"]), None);
        assert_eq!(parse(r#"{"mixers":{}}"#, &["System"]), None);
    }
}
