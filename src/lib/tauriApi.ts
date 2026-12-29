import { invoke } from '@tauri-apps/api/core'
import { listen } from '@tauri-apps/api/event'
import { getCurrentWindow } from '@tauri-apps/api/window'
import type { Api } from './api'
import { followMicLevel, followMixer } from './utilitySocket'
import type { Level, Overview, PickedApp } from './types'

const OVERVIEW_CHANGED = 'overview-changed'
const LEVELS = 'levels'

/** Installed apps by bundle ID, with their icons. Only screenshot mode asks. */
export const findApps = (bundleIds: string[]) => invoke<PickedApp[]>('find_apps', { bundleIds })

export const tauriApi: Api = {
  getOverview: () => invoke<Overview>('get_overview'),
  createDevices: () => invoke<Overview>('create_devices'),
  removeDevices: () => invoke<Overview>('remove_devices'),
  setKeepDevices: keep => invoke<Overview>('set_keep_devices', { keep }),
  setUseDefaults: enabled => invoke<Overview>('set_use_defaults', { enabled }),
  setAppChannel: (bundleId, name, channel) => invoke<Overview>('set_app_channel', { bundleId, name, channel }),
  setStartAtLogin: enabled => invoke<Overview>('set_start_at_login', { enabled }),
  setSuggestions: enabled => invoke<Overview>('set_suggestions', { enabled }),
  setShowQuietApps: enabled => invoke<Overview>('set_show_quiet_apps', { enabled }),
  runShow: () => invoke<void>('run_show'),
  setAsleep: asleep => invoke<Overview>('set_asleep', { asleep }),
  setDesign: (theme, liveLevels) => invoke<Overview>('set_design', { theme, liveLevels }),
  startUtility: () => invoke<Overview>('start_utility'),
  showUtility: () => invoke<void>('show_utility'),
  restartUtility: () => invoke<Overview>('restart_utility'),
  downloadUtility: () => invoke<void>('download_utility'),
  restartEngine: () => invoke<Overview>('restart_engine'),
  quit: () => invoke<void>('quit'),
  setOpenUtility: enabled => invoke<Overview>('set_open_utility', { enabled }),
  setSleepWithMac: enabled => invoke<Overview>('set_sleep_with_mac', { enabled }),
  setShowIn: place => invoke<Overview>('set_show_in', { place }),
  setFriendsHear: (source, on) => invoke<Overview>('set_friends_hear', { source, on }),
  installMicDriver: () => invoke<Overview>('install_mic_driver'),
  removeMicDriver: () => invoke<Overview>('remove_mic_driver'),
  dismissSuggestion: bundleId => invoke<Overview>('dismiss_suggestion', { bundleId }),
  pickApp: () => invoke<PickedApp | null>('pick_app'),

  onOverviewChanged(handler) {
    const unlisten = listen<Overview>(OVERVIEW_CHANGED, event => handler(event.payload))
    return () => void unlisten.then(fn => fn())
  },

  onLevels(handler) {
    const unlisten = listen<Level[]>(LEVELS, event => handler(event.payload))
    return () => void unlisten.then(fn => fn())
  },

  onMixerChanged: followMixer,
  onMicLevel: followMicLevel,

  onWindowFocus(handler) {
    const unlisten = getCurrentWindow().onFocusChanged(({ payload: focused }) => {
      if (focused) handler()
    })
    return () => void unlisten.then(fn => fn())
  },
}
