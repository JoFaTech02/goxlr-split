import { CircleAlert } from 'lucide-react'
import { useEffect } from 'react'
import { DeviceCard } from './components/devices/DeviceCard'
import { Header } from './components/layout/Header'
import { Toast } from './components/layout/Toast'
import { Board } from './components/mixer/Board'
import { SettingsCard } from './components/settings/SettingsCard'
import { DesignCard } from './components/settings/DesignCard'
import { ShowCard } from './components/settings/ShowCard'
import { api } from './lib/api'
import { MIC, hear, silence } from './lib/meters'
import { RETRY } from './lib/text'
import { btnSecondary, panel } from './lib/ui'
import { useAppStore } from './stores/appStore'
import { useDeviceStore } from './stores/deviceStore'

const REFRESH_MS = 5000

function App() {
  const load = useDeviceStore(s => s.load)
  const setOverview = useDeviceStore(s => s.setOverview)
  const setMixer = useDeviceStore(s => s.setMixer)
  const theme = useDeviceStore(s => s.overview?.theme ?? 'light')
  const liveLevels = useDeviceStore(s => s.overview?.liveLevels ?? true)

  useEffect(() => {
    document.documentElement.dataset.theme = theme
  }, [theme])

  // Levels are only listened to while somebody wants to see them, and they bypass the store:
  // at thirty a second they belong to the meter loop, not to React.
  useEffect(() => {
    if (!liveLevels) return silence()
    const stopApps = api.onLevels(levels => levels.forEach(l => hear(l.bundleId, l.level)))
    const stopMic = api.onMicLevel(level => hear(MIC, level))
    return () => {
      stopApps()
      stopMic()
      silence()
    }
  }, [liveLevels])

  useEffect(() => {
    void load()
    // Which apps are making sound changes without telling anyone. The window only exists while it is open.
    const refresh = window.setInterval(() => void load(), REFRESH_MS)
    const stopListening = api.onOverviewChanged(setOverview)
    const stopMixer = api.onMixerChanged(setMixer)
    const stopFocus = api.onWindowFocus(() => void load())
    return () => {
      window.clearInterval(refresh)
      stopListening()
      stopMixer()
      stopFocus()
    }
  }, [load, setOverview, setMixer])

  return (
    <div className="glass-backdrop relative flex h-full min-h-0 flex-col text-ink select-none">
      <Header />
      <main className="flex min-h-0 flex-1 flex-col p-4">
        <Content />
      </main>
      <Toast />
    </div>
  )
}

function Content() {
  const loaded = useDeviceStore(s => s.overview !== null)
  const loadError = useDeviceStore(s => s.loadError)
  const load = useDeviceStore(s => s.load)
  const view = useAppStore(s => s.view)

  if (loadError) {
    return (
      <div className={`${panel} flex items-start gap-3 p-4`}>
        <CircleAlert className="mt-2 size-4 shrink-0 text-danger" strokeWidth={1.75} />
        <p className="min-w-0 flex-1 py-1.5 text-body wrap-anywhere select-text">{loadError}</p>
        <button type="button" className={btnSecondary} onClick={() => void load()}>
          {RETRY}
        </button>
      </div>
    )
  }
  if (!loaded) return null
  // Both views fill the same frame and only fade in, so a switch never moves the window's edges.
  return (
    <div key={view} className="view-in flex min-h-0 flex-1 flex-col">
      {view === 'mixer' ? (
        <Board />
      ) : (
        <div className="-m-4 grid min-h-0 flex-1 grid-cols-2 items-start gap-6 overflow-y-auto p-4 [scrollbar-gutter:stable] max-[780px]:grid-cols-1">
          <div className="flex flex-col gap-6">
            <DeviceCard />
            <DesignCard />
            <ShowCard />
          </div>
          <SettingsCard />
        </div>
      )}
    </div>
  )
}

export default App
