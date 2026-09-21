import type { Api } from './api'
import type { AppRow, Overview, SplitDevice } from './types'

// Made-up data for working on the window in a browser. Add ?state=missing or
// ?state=offline to the URL to see the other states.

const state = new URLSearchParams(window.location.search).get('state')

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
  mixer: [
    { channel: 'Mic', fader: 'A', faderName: 'Mic', muted: false, volume: 100 },
    { channel: 'System', fader: 'D', faderName: 'System', muted: false, volume: 58 },
    { channel: 'Game', fader: null, faderName: null, muted: false, volume: 50 },
    { channel: 'Chat', fader: 'C', faderName: 'Discord', muted: false, volume: 73 },
    { channel: 'Music', fader: 'B', faderName: 'Spotify', muted: state === 'missing', volume: 66 },
    { channel: 'Sample', fader: null, faderName: null, muted: false, volume: 90 },
  ],
  streamMixExtras: state === 'missing' ? [] : ['Chat', 'Music', 'Game', 'System'],
  apps: [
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
  theme: (new URLSearchParams(window.location.search).get('theme') as Overview['theme']) ?? 'light',
  liveLevels: true,
  showIn: 'menu-bar',
}

if (state === 'missing') {
  overview.status.devices[2] = { ...device('Chat', 'output', 5), state: 'missing' }
  overview.status.devices[6] = { ...device('Chat Mic', 'input', 3), state: 'wrongChannels' }
}

// Real icons for the preview, when scripts/mock-icons.sh has put them in public/.
const icons = fetch('/mock-apps.json')
  .then(r => (r.ok ? (r.json() as Promise<{ bundleId: string; icon: string | null }[]>) : []))
  .catch(() => [])

const result = async (): Promise<Overview> => {
  const found = await icons
  overview = {
    ...overview,
    apps: overview.apps.map(a => ({ ...a, icon: found.find(f => f.bundleId === a.bundleId)?.icon ?? a.icon })),
  }
  return structuredClone(overview)
}

export const mockApi: Api = {
  getOverview: result,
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
  setShowIn: place => {
    overview = { ...overview, showIn: place }
    return result()
  },
  setFriendsHear: (source, on) => {
    const extras = overview.streamMixExtras.filter(s => s !== source)
    overview.streamMixExtras = on ? [...extras, source] : extras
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
      handler(overview.apps.filter(a => a.active).map(a => ({ bundleId: a.bundleId, level: 0.05 + Math.random() * 0.5 })))
    }, 83)
    return () => window.clearInterval(timer)
  },
  onMixerChanged: handler => {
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
    const timer = window.setInterval(() => handler(0.002 + Math.random() * 0.2), 100)
    return () => window.clearInterval(timer)
  },
  onWindowFocus: () => () => {},
}
