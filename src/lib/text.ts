import type { DeviceState, SplitDevice, SuggestionReason } from './types'

export const UNKNOWN_ERROR = 'Something went wrong. Try again.'
export const RETRY = 'Try again'

export const GOXLR_NOT_FOUND = 'GoXLR not connected'
export const GOXLR_UNPLUGGED_HINT = "Plug in your GoXLR and make sure it's on."

// When something is wrong
export const UTILITY_CLOSED = 'GoXLR Utility is closed'
export const UTILITY_CLOSED_HINT = 'It needs to be open for GoXLR Split to work.'
export const OPEN_UTILITY_NOW = 'Open GoXLR Utility'
export const UTILITY_STARTING = 'Opening GoXLR Utility'
export const UTILITY_STARTING_HINT = 'Setting everything up. This takes a moment.'
export const UTILITY_OPENED = 'GoXLR Utility is open'
export const UTILITY_OPENED_HINT = 'Your faders are ready.'
export const UTILITY_START_FAILED = "GoXLR Utility didn't open"
export const UTILITY_START_FAILED_HINT = 'Try opening it again.'
export const UTILITY_NO_MIXER = "GoXLR Utility can't find your GoXLR"
export const UTILITY_NO_MIXER_HINT = 'Restart it to try again.'
export const UTILITY_NOT_RESPONDING = 'GoXLR Utility stopped responding'
export const UTILITY_NOT_RESPONDING_HINT = 'It restarts by itself in a moment.'
export const UTILITY_STILL_NOT_RESPONDING_HINT = 'Restart it to get your faders back.'
export const UTILITY_RESTARTING = 'Restarting GoXLR Utility'
export const UTILITY_RESTARTING_HINT = 'Your faders will be back in a moment.'
export const RESTART_UTILITY = 'Restart'
export const UTILITY_NOT_INSTALLED = 'GoXLR Utility is not installed'
export const UTILITY_NOT_INSTALLED_HINT = 'Install it to use GoXLR Split.'
export const DOWNLOAD_UTILITY = 'Download from GitHub'
export const ENGINE_STOPPED = "Apps aren't reaching their faders"
export const ENGINE_STOPPED_HINT = 'Sound routing has stopped.'
export const RESTART_ENGINE = 'Restart'
export const LOAD_FAILED = "GoXLR Split couldn't load"
export const LOAD_FAILED_HINT = 'Try again, or quit and open it again.'
export const QUIT = 'Quit'

export const goxlrConnected = (name: string) => `${name} connected`
export const goxlrAsleep = (name: string) => `${name} asleep`

export const CREATE = 'Create devices'
export const REPAIR = 'Repair devices'
export const STATUS_CREATED = 'Created'
export const STATUS_REPAIRED = 'Repaired'

// Views
export const VIEW_MIXER = 'Mixer'
export const VIEW_SETUP = 'Setup'

// Apps on the board
export const ADD_APP = 'Add app'
export const ADD_APP_TITLE = 'Where should it play?'
export const ADD_APP_HEADING = 'Add an app'
export const WHICH_APP = 'Which app?'
export const BROWSE = 'Browse...'
export const BROWSE_TITLE = 'Pick any app from the Applications folder'
export const NO_QUICK_PICKS = 'Nothing else is using sound right now. Browse for the app.'
export const BACK = 'Back'
export const ADD_APP_HINT = 'It is remembered, and routed the moment it starts.'
export const CANCEL = 'Cancel'
export const faderChoice = (letter: string | null) => (letter ? `Fader ${letter}` : 'No fader')
export const SYSTEM = 'System'
export const MIC_CHANNEL = 'Mic'
export const BOARD_HINT = 'Drag an app to a fader, or click it.'
export const HIDDEN_CHANNELS_HINT = 'Channels without a fader are hidden.'
export const BOARD_FIRST_USE = 'Drag an app to a fader, or click it. macOS asks once for "System Audio Recording". Nothing is recorded.'
export const NOT_AN_APP = 'That is not an app. Pick one from the Applications folder.'
export const statusRouted = (name: string, channel: string) => `${name} now plays on ${channel}`
export const appTitle = (name: string, channel: string, running: boolean, active: boolean, routed: boolean) =>
  !routed
    ? `${name} - on System, untouched`
    : !running
      ? `${name} - not running. Starts on ${channel}.`
      : active
        ? `${name} - playing on ${channel}`
        : `${name} - waiting for sound`
export const moveAppTo = (name: string) => `Where ${name} plays`
export const suggestionTitle = (name: string, channel: string) => `${name} usually plays on ${channel}`
/** Why an app was suggested for a fader. A known app needs no explaining. */
export const REASON_TEXT: Record<SuggestionReason, string | null> = {
  usingMic: 'Uses your mic',
  knownApp: null,
  musicApp: 'Music app',
  chatApp: 'Chat app',
  game: 'Game',
}
export const ACCEPT_SUGGESTION = 'Yes'
export const DECLINE_SUGGESTION = 'No'
export const EVERYTHING_ELSE = 'Everything else plays here'
export const DROP_HERE = 'Drop an app here'

export const quietApps = (n: number) => (n === 1 ? '1 quiet app' : `${n} quiet apps`)
export const QUIET_TITLE = 'Open, but not making sound right now'

// Strips
export const NO_FADER = 'No fader'
export const MUTED = 'Muted'
/** Right after Wake, so a fader that stays down does not look like Wake failed. */
export const STILL_MUTED = 'Still muted'
export const faderLabel = (letter: string) => `Fader ${letter}`
export const MIC_HEARD = 'Apps hear'
/** The device name without the "(GoXLR)" every split device carries: on this card it is noise. */
export const shortDevice = (name: string) => name.replace(/\s*\([^)]*\)\s*$/, '')
export const FRIENDS_HEAR = 'Let others hear'
/** Not Chat: that is the others' own voices, and the GoXLR Utility refuses the route. */
export const FRIEND_SOURCES = ['Music', 'System', 'Game']
export const MIC_OK_HINT = 'Leave Input on Default in Discord and other apps.'
export const volumeText = (volume: number) => `${volume}%`
export const MIC_WRONG_HINT = 'Others may hear your music. Turn on the defaults in Setup.'
export const MIC_NONE = 'nothing'

export const devicesNeedAttention = (n: number) => (n === 1 ? '1 device needs attention' : `${n} devices need attention`)
export const DEVICES_PROBLEM = 'Needs attention:'
export const REMOVE = 'Remove'
export const removeConfirm = (n: number) => `Remove all ${n}?`
export const STATUS_REMOVED = 'Removed. "Keep devices in place" is now off.'

export const KEEP = 'Keep devices in place'
export const KEEP_HINT = 'Repairs them if they go missing or you change USB port.'
export const DEFAULTS = 'Use System and Chat Mic as the Mac\'s defaults'
export const DEFAULTS_HINT = 'Apps that do not choose for themselves play on System and hear the Chat Mic.'
const NONE = 'none'
export const defaultsNow = (output: string | null, input: string | null) =>
  `Now: sound on ${output ?? NONE}, mic from ${input ?? NONE}.`
export const LOGIN = 'Start at login'
export const LOGIN_HINT = 'Opens in the menu bar without a window.'
export const OPEN_UTILITY = 'Start the GoXLR Utility too'
export const OPEN_UTILITY_HINT = 'In the background, when GoXLR Split starts. It reads the faders.'
export const UTILITY = 'GoXLR Utility'
export const UTILITY_HINT = 'For lights, effects and mic settings.'
export const UTILITY_OPEN = 'Open'
export const UTILITY_OPEN_TITLE = 'Open GoXLR Utility'
export const SUGGEST = 'Suggest a fader for known apps'
export const SUGGEST_HINT = 'From what an app is (music, chat, game) and whether it is using your mic. Only ever a suggestion.'
export const QUIET = 'Show quiet apps'
export const QUIET_HINT = 'List every open app that can make sound, not just the ones playing.'

// Design
export const DESIGN = 'Design'
export const THEME = 'Theme'
export const THEME_NAMES = { light: 'Light', dark: 'Dark', system: 'System' } as const
export const LIVE_LEVELS = 'Live levels on the bars'
export const LIVE_LEVELS_HINT = 'Bars light up with the sound going through, the mic included.'
export const SHOW_IN = 'Show in'
export const PLACE_NAMES = { 'menu-bar': 'Menu bar', dock: 'Dock', both: 'Both' } as const

// Show
export const SHOW = 'Fader show'
export const SHOW_HINT = 'A silent wave across the faders. Everything goes back after.'
export const RUN_SHOW = 'Run the show'
export const SHOW_RUNNING = 'Running...'
export const STATUS_SHOW_DONE = 'Show over. Everything is back where it was.'

// Sleep
export const SLEEP = 'Sleep'
export const WAKE = 'Wake'
export const ASLEEP = 'GoXLR is sleeping'
export const ASLEEP_HINT = 'Wake it to get it up and running.'
export const SLEEPING = 'Sleeping…'
export const WAKING = 'Waking…'
export const SLEEP_TITLE = 'Loads your Sleep profile: lights off, faders down'
export const WAKE_TITLE = 'Loads your profile as saved'
export const SLEEP_WITH_MAC = 'Sleep when the Mac sleeps'
export const SLEEP_WITH_MAC_HINT = 'The GoXLR wakes when you are back. A locked screen does not count.'
export const SLEEP_NO_PROFILE_TITLE = 'Needs a profile named Sleep in the GoXLR Utility'

/** Shown for a device that needs attention. Healthy devices get no text. */
export const STATE_TEXT: Record<DeviceState, string | null> = {
  ok: null,
  offline: null,
  missing: 'Missing',
  stale: 'Made for another USB port',
  wrongChannels: 'Wrong channels',
}

export const deviceTitle = (d: SplitDevice, goxlr: string | null) => {
  const name = goxlr ? `${d.label} (${goxlr})` : d.label
  const channels = `${d.direction === 'output' ? 'out' : 'in'} ${d.left}-${d.right}`
  const problem = STATE_TEXT[d.state]
  return problem ? `${name}, ${channels} - ${problem}` : `${name}, ${channels}`
}

// Setup steps
export const SETUP_TITLE = 'Set up GoXLR Split'
export const SETUP_LEAD = 'Five steps. Each one can be undone later in Setup.'
export const STEP_GOXLR = 'Find the GoXLR'
export const STEP_GOXLR_UTILITY = 'Open the GoXLR Utility to see fader names.'
export const STEP_GOXLR_TODO = 'Plug in the GoXLR and switch it on.'
export const STEP_DEVICES = 'Create the GoXLR sound devices'
export const STEP_DEVICES_TODO = 'One for each GoXLR channel, as on Windows, so apps can pick one.'
export const STEP_MIC = 'Add the Chat Mic for Discord'
export const STEP_MIC_TODO =
  'Discord and Chrome only hear a mic\'s first two channels. This Chat Mic gives them your voice there. macOS asks for your password.'
export const STEP_MIC_OUTDATED = 'A newer Chat Mic comes with this version. macOS asks for your password.'
export const ADD_MIC = 'Add it'
export const UPDATE_MIC = 'Update it'
export const STEP_DEFAULTS = 'Use them on the Mac'
export const STEP_DEFAULTS_TODO = 'Mac sound goes to System. Calls hear Chat Mic.'
export const USE_THEM = 'Use them'
export const STEP_APP = 'Put your first app on a fader'
export const STEP_APP_TODO = 'For example Spotify on Music.'
export const OPEN_MIXER = 'Open the mixer'
export const FINISH = 'Done'
export const SETUP_AGAIN = 'Run setup again'
export const SETUP_OK = 'Set up and working'
export const setupOkLine = (devices: number) =>
  `${devices} GoXLR devices on this Mac. Mac sound plays on System, calls hear Chat Mic.`
// Setup groups
export const GROUP_DEVICES = 'Devices'
export const GROUP_APPS = 'Apps'
export const GROUP_APP = 'GoXLR Split'
export const MIC_DRIVER = 'Chat Mic for Discord'
export const MIC_DRIVER_ON_HINT = 'In Discord, leave Input on Default and turn off Noise Suppression and Echo Cancellation.'
export const MIC_DRIVER_OFF_HINT = 'Without it Discord and Chrome hear the Stream Mix. Adding it asks for your password.'
export const MIC_DRIVER_OUTDATED_HINT = 'A newer Chat Mic comes with this version. Updating asks for your password.'
export const MIC_DRIVER_ADD = 'Add'
export const MIC_DRIVER_UPDATE = 'Update'
export const MIC_DRIVER_REMOVE_CONFIRM = 'Remove Chat Mic?'
export const REMOVE_TITLE = 'Remove the devices'
export const removeHint = (n: number) => `Takes all ${n} away again.`
export const SHOW_IN_HINT = 'Where GoXLR Split lives.'
export const UNDO = 'Undo'
