// Mirrors the structs in src-tauri/src/split.rs, router.rs and commands/devices.rs.

export type DeviceState = 'ok' | 'missing' | 'stale' | 'wrongChannels' | 'offline'

export type Direction = 'output' | 'input'

export type SplitDevice = {
  label: string
  direction: Direction
  left: number
  right: number
  state: DeviceState
}

export type Status = {
  /** The GoXLR's name as macOS shows it, or null when it is not connected. */
  goxlr: string | null
  devices: SplitDevice[]
  /** The Mac's current default devices, named as System Settings names them. */
  defaultOutput: string | null
  defaultInput: string | null
  /** True when those are our System and Chat Mic. */
  defaultsAreOurs: boolean
}

/** One row of the Apps list: a routed app, a running app that uses sound, or both. */
export type AppRow = {
  bundleId: string
  name: string
  /** The app's own icon as a base64 PNG, when it could be found. */
  icon: string | null
  /** The output it is sent to. System means it is not routed at all. */
  channel: string
  running: boolean
  /** True while it is making sound right now, routed or not. */
  playing: boolean
  /** True while its sound is being caught and replayed. */
  active: boolean
  error: string | null
  /** Where an app like this usually belongs, while it is on System and the user has not said no. */
  suggestion: string | null
  /** Why it was suggested. */
  suggestionReason: SuggestionReason | null
}

export type SuggestionReason = 'usingMic' | 'knownApp' | 'musicApp' | 'chatApp' | 'game'

/** One of the GoXLR's outputs as the mixer has it set up. */
export type MixerChannel = {
  channel: string
  /** A, B, C or D when a physical fader controls it. */
  fader: string | null
  /** What is written on that fader's display. */
  faderName: string | null
  muted: boolean
  /** 0 to 100. */
  volume: number
}

/** How loud one routed app is right now, 0 to 1. */
export type Level = {
  bundleId: string
  level: number
}

/** An app picked by hand in the file dialog. */
export type PickedApp = {
  bundleId: string
  name: string
  icon: string | null
}

export type Overview = {
  status: Status
  /** Unless it is ready, `mixer` is the layout the GoXLR Utility last had. */
  utility: UtilityState
  /** Apps are routed, and what routes them has died. */
  engineStopped: boolean
  mixer: MixerChannel[]
  /** What the Chat Mic carries besides the mic: what others on a call hear too. Empty when nothing, or unknown. */
  chatMicExtras: string[]
  /** The desk is asleep: the Sleep profile is loaded. */
  asleep: boolean
  /** The GoXLR Utility runs and has a profile named Sleep. */
  canSleep: boolean
  /** GoXLR Split's own Chat Mic driver, against the copy inside the app. */
  micDriver: MicDriverState
  apps: AppRow[]
  keepDevices: boolean
  useDefaults: boolean
  startAtLogin: boolean
  suggestions: boolean
  showQuietApps: boolean
  theme: Theme
  liveLevels: boolean
  showIn: Place
  /** Start the GoXLR Utility along with this app. */
  openUtility: boolean
  /** Put the desk to sleep when the Mac sleeps. */
  sleepWithMac: boolean
}

/** reconnecting: it had the mixer and is about to have it again, as after a plug-in.
 *  notResponding: about to be restarted. stillNotResponding: has been, and it did not help. */
export type UtilityState =
  | 'ready'
  | 'starting'
  | 'restarting'
  | 'reconnecting'
  | 'noMixer'
  | 'notResponding'
  | 'stillNotResponding'
  | 'startFailed'
  | 'closed'
  | 'notInstalled'

export type MicDriverState = 'missing' | 'outdated' | 'ready'

export type Place = 'menu-bar' | 'dock' | 'both'

export type Theme = 'light' | 'dark' | 'system'
