import type { DeviceState, SplitDevice, SuggestionReason } from './types'

export const UNKNOWN_ERROR = 'Something went wrong. Try again.'
export const RETRY = 'Try again'

export const GOXLR_NOT_FOUND = 'GoXLR not found'
export const goxlrConnected = (name: string) => `${name} connected`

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
export const STEP_APP = '1. Which app?'
export const STEP_FADER = '2. Which fader?'
export const BROWSE = 'Browse...'
export const BROWSE_TITLE = 'Pick any app from the Applications folder'
export const NO_QUICK_PICKS = 'Nothing else is using sound right now. Browse for the app.'
export const ADD = 'Add'
export const addTo = (app: string, fader: string) => `Add ${app} to ${fader}`
export const CLOSE = 'Close'
export const CHOOSE_APP = 'Choose an app...'
export const CHANGE_APP = 'Change'
export const CHOOSE_APP_FIRST = 'Choose the app, then its fader.'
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
export const faderLabel = (letter: string) => `Fader ${letter}`
export const UTILITY_OFF = 'Open the GoXLR Utility to see the fader positions.'
export const MIC_HEARD = 'Apps hear'
/** The device name without the "(GoXLR)" every split device carries: on this card it is noise. */
export const shortDevice = (name: string) => name.replace(/\s*\([^)]*\)\s*$/, '')
export const FRIENDS_HEAR = 'Others also hear'
export const FRIEND_SOURCES = ['Music', 'Chat', 'System', 'Game']
export const MIC_OK_HINT = 'Leave Input on Default in Discord and other apps.'
export const streamMixWarning = (extras: string[]) => `Others may also hear ${extras.join(', ')}.`
export const STREAM_MIX_FIX = 'Untick them under Stream Mix in the GoXLR Utility\'s Routing.'
export const volumeText = (volume: number) => `${volume}%`
export const MIC_WRONG_HINT = 'Others may hear your music. Turn on the defaults in Setup.'
export const MIC_NONE = 'nothing'

// Devices
export const DEVICES = 'Devices'
export const OUTPUTS = 'Outputs'
export const INPUTS = 'Inputs'
export const DEVICES_READY = 'All set up'
export const devicesNeedAttention = (n: number) => (n === 1 ? '1 device needs attention' : `${n} devices need attention`)
export const DEVICES_OFFLINE = 'Plug in the GoXLR and switch it on'
export const DEVICES_HINT =
  'GoXLR Split adds a sound device to your Mac for each GoXLR channel, so apps can pick one. Remove takes them away again.'
export const DEVICES_PROBLEM = 'Needs attention:'
export const REMOVE = 'Remove'
export const removeConfirm = (n: number) => `Remove all ${n}?`
export const STATUS_REMOVED = 'Removed. "Keep devices in place" is now off.'

// Settings
export const SETTINGS = 'Settings'
export const KEEP = 'Keep devices in place'
export const KEEP_HINT = 'Puts them back when the GoXLR is plugged in.'
export const DEFAULTS = 'Use System and Chat Mic as the Mac\'s defaults'
export const DEFAULTS_HINT = 'Apps that do not choose for themselves play on System and hear the Chat Mic.'
const NONE = 'none'
export const defaultsNow = (output: string | null, input: string | null) =>
  `Now: sound on ${output ?? NONE}, mic from ${input ?? NONE}.`
export const LOGIN = 'Start at login'
export const LOGIN_HINT = 'Opens in the menu bar without a window.'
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
