import type { Api } from './api'
import { screenshotMode } from './screenshot'
import { findApps } from './tauriApi'
import type { AppRow, MixerChannel, Overview, PickedApp, SplitDevice, UtilityState } from './types'

// Made-up data, for two things:
// - Working on the window in a browser (`npm run dev`). Add ?state=missing or ?state=offline
//   to the URL to see the other states, and ?theme=dark for the dark theme.
// - Screenshot mode (the app started with --screenshot): a tidy desk that holds still,
//   with the real icons of the apps installed on this Mac.

const params = new URLSearchParams(window.location.search)
const state = screenshotMode ? null : params.get('state')

const device = (label: string, direction: SplitDevice['direction'], left: number): SplitDevice => ({
  label,
  direction,
  left,
  right: left + 1,
  state: state === 'offline' ? 'offline' : 'ok',
})

const app = (bundleId: string, name: string, channel = 'System', rest: Partial<AppRow> = {}): AppRow => ({
  bundleId,
  name,
  icon: null,
  channel,
  running: true,
  playing: channel !== 'System',
  active: channel !== 'System',
  error: null,
  suggestion: null,
  suggestionReason: null,
  ...rest,
})

/** One ordinary evening: music on Spotify, a call on Discord, the rest on System. */
const SHOWCASE_MIXER: MixerChannel[] = [
  { channel: 'Mic', fader: 'A', faderName: 'Mic', muted: false, volume: 82 },
  { channel: 'System', fader: 'D', faderName: 'System', muted: false, volume: 45 },
  { channel: 'Game', fader: null, faderName: null, muted: false, volume: 50 },
  { channel: 'Chat', fader: 'C', faderName: 'Discord', muted: false, volume: 72 },
  { channel: 'Music', fader: 'B', faderName: 'Spotify', muted: false, volume: 64 },
  { channel: 'Sample', fader: null, faderName: null, muted: false, volume: 90 },
]

/** Apps that ship with macOS, and common ones. One that is not installed shows its first letter. */
const SHOWCASE_APPS: AppRow[] = [
  app('com.spotify.client', 'Spotify', 'Music'),
  app('com.hnc.Discord', 'Discord', 'Chat'),
  app('com.google.Chrome', 'Google Chrome', 'Chat'),
  app('com.apple.Safari', 'Safari', 'System', { playing: true }),
  app('com.apple.FaceTime', 'FaceTime', 'System', { suggestion: 'Chat', suggestionReason: 'usingMic' }),
  app('com.apple.mail', 'Mail'),
  app('notion.id', 'Notion'),
  app('com.apple.MobileSMS', 'Messages'),
]

/** How loud each routed app is on the showcase desk. The meters sway a little around these. */
const SHOWCASE_LEVELS: Record<string, number> = {
  'com.spotify.client': 0.6,
  'com.hnc.Discord': 0.38,
  'com.google.Chrome': 0.26,
}
const SHOWCASE_MIC = 0.3

/** `?state=closed` and so on show the mixer as it is when the GoXLR Utility is not there, and
 *  `?state=asleep` as it is when the desk sleeps. */
const UTILITY_STATES: UtilityState[] = [
  'starting',
  'restarting',
  'reconnecting',
  'noMixer',
  'notResponding',
  'stillNotResponding',
  'startFailed',
  'closed',
  'notInstalled',
]

const openUtility = (utility: UtilityState) => {
  overview = { ...overview, utility }
  window.setTimeout(() => {
    overview = { ...overview, utility: 'ready', canSleep: true }
  }, 2000)
  return result()
}

let overview: Overview = {
  status: {
    goxlr: state === 'offline' ? null : 'GoXLR',
    devices: [
      device('System', 'output', 1),
      device('Game', 'output', 3),
      device('Chat', 'output', 5),
      device('Music', 'output', 7),
      device('Sample', 'output', 9),
      device('Stream Mix', 'input', 1),
      device('Chat Mic', 'input', 3),
      device('Sampler', 'input', 5),
    ],
    defaultOutput: 'System (GoXLR)',
    defaultInput: 'Chat Mic (GoXLR)',
    defaultsAreOurs: true,
  },
  utility: UTILITY_STATES.find(s => s === state) ?? 'ready',
  engineStopped: state === 'engineStopped',
  mixer: screenshotMode ? SHOWCASE_MIXER : [
    { channel: 'Mic', fader: 'A', faderName: 'Mic', muted: false, volume: 100 },
    { channel: 'System', fader: 'D', faderName: 'System', muted: false, volume: 58 },
    { channel: 'Game', fader: null, faderName: null, muted: false, volume: 50 },
    { channel: 'Chat', fader: 'C', faderName: 'Discord', muted: false, volume: 73 },
    { channel: 'Music', fader: 'B', faderName: 'Spotify', muted: state === 'missing', volume: 66 },
    { channel: 'Sample', fader: null, faderName: null, muted: false, volume: 90 },
  ],
  chatMicExtras: screenshotMode || state === 'missing' ? [] : ['Music', 'Game', 'System'],
  micDriver: state === 'missing' ? 'missing' : 'ready',
  apps: screenshotMode ? SHOWCASE_APPS : [
    app('com.hnc.Discord', 'Discord', 'System', { active: false, suggestion: 'Chat', suggestionReason: 'usingMic' }),
    app('com.google.Chrome', 'Google Chrome', 'System', { playing: true }),
    app('notion.id', 'Notion'),
    app('com.apple.mail', 'Mail'),
    app('com.apple.Terminal', 'Terminal'),
    app('com.apple.audio.AudioMIDISetup', 'Audio MIDI Setup'),
    app('com.spotify.client', 'Spotify', 'Music'),
    app('com.valvesoftware.steam', 'Steam', 'Game', { active: false }),
  ],
  keepDevices: true,
  useDefaults: true,
  startAtLogin: false,
  suggestions: true,
  showQuietApps: false,
  theme: screenshotMode?.theme ?? (params.get('theme') as Overview['theme'] | null) ?? 'light',
  liveLevels: true,
  showIn: 'menu-bar',
  openUtility: true,
  sleepWithMac: false,
  asleep: state === 'asleep',
  canSleep: !UTILITY_STATES.some(s => s === state),
}

if (state === 'missing') {
  overview.status.devices[2] = { ...device('Chat', 'output', 5), state: 'missing' }
  overview.status.devices[6] = { ...device('Chat Mic', 'input', 3), state: 'wrongChannels' }
}

// The browser preview has no way to reach the apps, so it shows their first letters.
const icons: Promise<PickedApp[]> = screenshotMode
  ? findApps(overview.apps.map(a => a.bundleId)).catch(() => [])
  : Promise.resolve([])

/** A slow, small sway, different for each meter, so a picture never catches one at zero. */
const sway = (base: number, seed: number) => base + Math.sin(performance.now() / 700 + seed) * 0.03

const result = async (): Promise<Overview> => {
  const found = await icons
  overview = {
    ...overview,
    apps: overview.apps.map(a => ({ ...a, icon: found.find(f => f.bundleId === a.bundleId)?.icon ?? a.icon })),
  }
  return structuredClone(overview)
}

export const mockApi: Api = {
  getOverview: () => (state === 'broken' ? Promise.reject(new Error('Made to fail')) : result()),
  createDevices: () => {
    overview.status.devices = overview.status.devices.map(d => ({ ...d, state: 'ok' }))
    return result()
  },
  removeDevices: () => {
    overview.status.devices = overview.status.devices.map(d => ({ ...d, state: 'missing' }))
    overview.keepDevices = false
    return result()
  },
  setKeepDevices: keep => {
    overview.keepDevices = keep
    return result()
  },
  setUseDefaults: enabled => {
    overview.useDefaults = enabled
    return result()
  },
  setAppChannel: (bundleId, name, channel) => {
    const existing = overview.apps.find(a => a.bundleId === bundleId)
    if (existing) {
      existing.suggestion = null
      existing.channel = channel
      existing.active = channel !== 'System' && existing.running
    } else {
      overview.apps.push(app(bundleId, name, channel, { running: false, playing: false, active: false }))
    }
    return result()
  },
  setStartAtLogin: enabled => {
    overview.startAtLogin = enabled
    return result()
  },
  setSuggestions: enabled => {
    overview.suggestions = enabled
    return result()
  },
  setShowQuietApps: enabled => {
    overview.showQuietApps = enabled
    return result()
  },
  runShow: () => new Promise(resolve => window.setTimeout(resolve, 3000)),
  setDesign: (theme, liveLevels) => {
    overview = { ...overview, theme, liveLevels }
    return result()
  },
  setAsleep: asleep => {
    overview = { ...overview, asleep }
    return result()
  },
  startUtility: () => openUtility('starting'),
  showUtility: () => new Promise(resolve => window.setTimeout(resolve, 500)),
  restartUtility: () => openUtility('restarting'),
  downloadUtility: async () => {},
  restartEngine: () => {
    overview = { ...overview, engineStopped: false }
    return result()
  },
  quit: async () => {},
  setOpenUtility: enabled => {
    overview.openUtility = enabled
    return result()
  },
  setSleepWithMac: enabled => {
    overview.sleepWithMac = enabled
    return result()
  },
  setShowIn: place => {
    overview = { ...overview, showIn: place }
    return result()
  },
  setFriendsHear: (source, on) => {
    const extras = overview.chatMicExtras.filter(s => s !== source)
    overview.chatMicExtras = on ? [...extras, source] : extras
    return result()
  },
  installMicDriver: () => {
    overview.micDriver = 'ready'
    return result()
  },
  removeMicDriver: () => {
    overview.micDriver = 'missing'
    return result()
  },
  dismissSuggestion: bundleId => {
    overview.apps = overview.apps.filter(a => a.bundleId !== bundleId || a.running)
    overview.apps.forEach(a => {
      if (a.bundleId === bundleId) a.suggestion = null
    })
    return result()
  },
  pickApp: async () => ({ bundleId: 'us.zoom.xos', name: 'zoom.us', icon: null }),
  onOverviewChanged: () => () => {},
  onLevels: handler => {
    const timer = window.setInterval(() => {
      const active = overview.apps.filter(a => a.active)
      handler(
        active.map((a, i) => ({
          bundleId: a.bundleId,
          level: screenshotMode ? sway(SHOWCASE_LEVELS[a.bundleId] ?? 0.3, i) : 0.05 + Math.random() * 0.5,
        })),
      )
    }, 83)
    return () => window.clearInterval(timer)
  },
  onMixerChanged: handler => {
    // A screenshot wants the faders to hold still.
    if (screenshotMode || overview.utility !== 'ready') return () => {}
    // Somebody riding the Discord fader.
    let t = 0
    const timer = window.setInterval(() => {
      t += 0.15
      overview.mixer = overview.mixer.map(c =>
        c.channel === 'Chat' ? { ...c, volume: Math.round(60 + Math.sin(t) * 25) } : c,
      )
      handler(structuredClone(overview.mixer))
    }, 150)
    return () => window.clearInterval(timer)
  },
  onMicLevel: handler => {
    const timer = window.setInterval(
      () => handler(screenshotMode ? sway(SHOWCASE_MIC, 9) : 0.002 + Math.random() * 0.2),
      100,
    )
    return () => window.clearInterval(timer)
  },
  onWindowFocus: () => () => {},
}
