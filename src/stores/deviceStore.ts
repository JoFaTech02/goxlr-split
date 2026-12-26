import { useEffect, useState } from 'react'
import { create } from 'zustand'
import { api, errorMessage } from '../lib/api'
import type { DeviceState, MixerChannel, Overview, Place, Theme, UtilityState } from '../lib/types'

/** States the Create or Repair button can fix. */
const FIXABLE: DeviceState[] = ['missing', 'stale', 'wrongChannels']

type DeviceStoreState = {
  overview: Overview | null
  loadError: string | null
  busy: boolean
  load: () => Promise<void>
  setOverview: (overview: Overview) => void
  setMixer: (mixer: MixerChannel[]) => void
  /** These reject with the backend's message, so the caller can show it. */
  createDevices: () => Promise<void>
  removeDevices: () => Promise<void>
  setKeepDevices: (keep: boolean) => Promise<void>
  setUseDefaults: (enabled: boolean) => Promise<void>
  setAppChannel: (bundleId: string, name: string, channel: string) => Promise<void>
  setStartAtLogin: (enabled: boolean) => Promise<void>
  dismissSuggestion: (bundleId: string) => Promise<void>
  setSuggestions: (enabled: boolean) => Promise<void>
  setShowQuietApps: (enabled: boolean) => Promise<void>
  setDesign: (theme: Theme, liveLevels: boolean) => Promise<void>
  setFriendsHear: (source: string, on: boolean) => Promise<void>
  installMicDriver: () => Promise<void>
  removeMicDriver: () => Promise<void>
  setShowIn: (place: Place) => Promise<void>
  startUtility: () => Promise<void>
  restartUtility: () => Promise<void>
  restartEngine: () => Promise<void>
  setOpenUtility: (enabled: boolean) => Promise<void>
  setSleepWithMac: (enabled: boolean) => Promise<void>
  setAsleep: (asleep: boolean) => Promise<void>
  /** While the desk is on its way back from sleep. */
  waking: boolean
}

/** Loading the profile takes the desk about a second. A little more, so the card gets to show it. */
const WAKING_MS = 1500

export const useDeviceStore = create<DeviceStoreState>()((set, get) => {
  const run = async (action: () => Promise<Overview>) => {
    if (get().busy) return
    set({ busy: true })
    try {
      set({ overview: await action(), loadError: null })
    } finally {
      set({ busy: false })
    }
  }

  return {
    overview: null,
    loadError: null,
    busy: false,
    waking: false,
    load: async () => {
      try {
        const overview = await api.getOverview()
        // The regular look usually finds nothing new. Keeping the same object then spares the
        // whole board a re-render.
        if (get().loadError === null && JSON.stringify(overview) === JSON.stringify(get().overview)) return
        set({ overview, loadError: null })
      } catch (e) {
        set({ loadError: errorMessage(e) })
      }
    },
    setOverview: overview => set({ overview, loadError: null }),
    // Only a running Utility sends these.
    setMixer: mixer => set(s => (s.overview ? { overview: { ...s.overview, mixer, utility: 'ready' } } : s)),
    createDevices: () => run(api.createDevices),
    removeDevices: () => run(api.removeDevices),
    setKeepDevices: keep => run(() => api.setKeepDevices(keep)),
    setAppChannel: (bundleId, name, channel) => run(() => api.setAppChannel(bundleId, name, channel)),
    setUseDefaults: enabled => run(() => api.setUseDefaults(enabled)),
    setStartAtLogin: enabled => run(() => api.setStartAtLogin(enabled)),
    dismissSuggestion: bundleId => run(() => api.dismissSuggestion(bundleId)),
    setSuggestions: enabled => run(() => api.setSuggestions(enabled)),
    setShowQuietApps: enabled => run(() => api.setShowQuietApps(enabled)),
    setDesign: (theme, liveLevels) => run(() => api.setDesign(theme, liveLevels)),
    setFriendsHear: (source, on) => run(() => api.setFriendsHear(source, on)),
    installMicDriver: () => run(api.installMicDriver),
    removeMicDriver: () => run(api.removeMicDriver),
    startUtility: () => run(api.startUtility),
    restartUtility: () => run(api.restartUtility),
    restartEngine: () => run(api.restartEngine),
    setOpenUtility: enabled => run(() => api.setOpenUtility(enabled)),
    setSleepWithMac: enabled => run(() => api.setSleepWithMac(enabled)),
    setShowIn: place => run(() => api.setShowIn(place)),
    setAsleep: async asleep => {
      if (asleep || get().busy) return run(() => api.setAsleep(asleep))
      const shown = new Promise(resolve => window.setTimeout(resolve, WAKING_MS))
      set({ waking: true })
      try {
        await run(() => api.setAsleep(false))
        await shown
      } finally {
        set({ waking: false })
      }
    },
  }
})

export const useUtilityOn = () => useDeviceStore(s => s.overview?.utility === 'ready')

export const useConnected = () => useDeviceStore(s => s.overview?.status.goxlr != null)

/** What keeps the mixer from being used or trusted, the worst first. */
export type BoardProblem = 'unplugged' | 'engineStopped' | Exclude<UtilityState, 'ready' | 'reconnecting'>

/** Long enough to read that it worked, before the mixer comes back. */
const OPENED_MS = 1600

export const useProblem = () =>
  useDeviceStore((s): BoardProblem | null => {
    if (!s.overview?.status.goxlr) return 'unplugged'
    if (s.overview.engineStopped) return 'engineStopped'
    const { utility } = s.overview
    return utility === 'ready' || utility === 'reconnecting' ? null : utility
  })

/** The problem, that the desk sleeps, or for a moment after the Utility came up, that it did. */
export const useBoardNotice = (): BoardProblem | 'asleep' | 'opened' | null => {
  const problem = useProblem()
  // The same card all the way up: it shows the waking too.
  const asleep = useDeviceStore(s => s.waking || (s.overview?.asleep ?? false))
  const [last, setLast] = useState(problem)
  const [opened, setOpened] = useState(false)
  if (problem !== last) {
    setLast(problem)
    setOpened(problem === null && last !== 'unplugged' && last !== 'engineStopped')
  }
  useEffect(() => {
    if (!opened) return
    const timer = window.setTimeout(() => setOpened(false), OPENED_MS)
    return () => window.clearTimeout(timer)
  }, [opened])
  return problem ?? (asleep ? 'asleep' : opened ? 'opened' : null)
}

/** 'create' when any device is missing, 'repair' when some only need fixing, null when there is nothing to do. */
export const useFixAction = () =>
  useDeviceStore(s => {
    const status = s.overview?.status
    if (!status?.goxlr) return null
    if (status.devices.some(d => d.state === 'missing')) return 'create'
    return status.devices.some(d => FIXABLE.includes(d.state)) ? 'repair' : null
  })

/** Devices that are fine, or cannot be judged because the GoXLR is unplugged. */
export const useHealthyCount = () =>
  useDeviceStore(s => s.overview?.status.devices.filter(d => d.state === 'ok').length ?? 0)

export const useExistingCount = () =>
  useDeviceStore(s => s.overview?.status.devices.filter(d => d.state !== 'missing').length ?? 0)
