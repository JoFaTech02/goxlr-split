import { mockApi } from './mockApi'
import { screenshotMode } from './screenshot'
import { tauriApi } from './tauriApi'
import { UNKNOWN_ERROR } from './text'
import type { Level, MixerChannel, Overview, PickedApp, Place, Theme } from './types'

export type Api = {
  getOverview: () => Promise<Overview>
  createDevices: () => Promise<Overview>
  removeDevices: () => Promise<Overview>
  setKeepDevices: (keep: boolean) => Promise<Overview>
  setUseDefaults: (enabled: boolean) => Promise<Overview>
  setAppChannel: (bundleId: string, name: string, channel: string) => Promise<Overview>
  setStartAtLogin: (enabled: boolean) => Promise<Overview>
  setSuggestions: (enabled: boolean) => Promise<Overview>
  setShowQuietApps: (enabled: boolean) => Promise<Overview>
  setDesign: (theme: Theme, liveLevels: boolean) => Promise<Overview>
  /** Starts the GoXLR Utility without bringing its window up. */
  startUtility: () => Promise<Overview>
  /** Brings its window up, in front of the others. Resolves when the window is there. */
  showUtility: () => Promise<void>
  /** Closes it, by force if it has frozen, and starts it again. */
  restartUtility: () => Promise<Overview>
  /** Opens its download page in the browser. */
  downloadUtility: () => Promise<void>
  restartEngine: () => Promise<Overview>
  quit: () => Promise<void>
  setOpenUtility: (enabled: boolean) => Promise<Overview>
  setSleepWithMac: (enabled: boolean) => Promise<Overview>
  setShowIn: (place: Place) => Promise<Overview>
  /** Adds one of the Mac's channels to what friends on a call hear, or takes it out. */
  setFriendsHear: (source: string, on: boolean) => Promise<Overview>
  /** macOS asks for the password, then the Mac's sound stops for a second while the audio server restarts. */
  installMicDriver: () => Promise<Overview>
  removeMicDriver: () => Promise<Overview>
  /** Resolves when the show is over and everything is back where it was. */
  runShow: () => Promise<void>
  /** Asleep: the Sleep profile loaded. Awake: the profile that was active, as saved. */
  setAsleep: (asleep: boolean) => Promise<Overview>
  /** "No thanks" to a routing suggestion. It is not offered again. */
  dismissSuggestion: (bundleId: string) => Promise<Overview>
  /** Opens the file dialog. Null when the user cancels or picks something that is not an app. */
  pickApp: () => Promise<PickedApp | null>
  /** Fires when the backend saw the Mac's audio devices or a route change. Returns the unsubscribe function. */
  onOverviewChanged: (handler: (overview: Overview) => void) => () => void
  /** About twenty times a second while a routed app exists and the window is open. */
  onLevels: (handler: (levels: Level[]) => void) => () => void
  /** While the window is open: the mixer as it changes, pushed by the GoXLR Utility. */
  onMixerChanged: (handler: (mixer: MixerChannel[]) => void) => () => void
  /** While the window is open: how loud the microphone is, 0 to 1, about twenty times a second. */
  onMicLevel: (handler: (level: number) => void) => () => void
  onWindowFocus: (handler: () => void) => () => void
}

// Outside Tauri (plain `npm run dev` in a browser), and in screenshot mode, the window runs on made-up data.
export const api: Api = '__TAURI_INTERNALS__' in window && !screenshotMode ? tauriApi : mockApi

export function errorMessage(e: unknown): string {
  return typeof e === 'string' ? e : e instanceof Error ? e.message : UNKNOWN_ERROR
}
