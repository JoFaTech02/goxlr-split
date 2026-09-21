import { FolderOpen, X } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { api, errorMessage } from '../../lib/api'
import {
  ADD,
  ADD_APP_HEADING,
  ADD_APP_HINT,
  BROWSE,
  BROWSE_TITLE,
  CANCEL,
  CLOSE,
  NOT_AN_APP,
  NO_QUICK_PICKS,
  STEP_APP,
  STEP_FADER,
  SYSTEM,
  addTo,
  faderChoice,
  statusRouted,
} from '../../lib/text'
import type { MixerChannel, PickedApp } from '../../lib/types'
import { btnIcon, btnPrimary, btnSecondary, dialog, hint, scrim, stepLabel, tile, tileOn } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import { AppIcon } from './AppChip'

/** How many running apps are offered as one-click picks. More than this is a list, not a choice. */
const QUICK_PICKS = 8

/** Add an app in two steps on one sheet: which app, then which fader. */
export function AddAppDialog({ outputs }: { outputs: MixerChannel[] }) {
  const adding = useAppStore(s => s.adding)
  if (!adding) return null
  // Mounted fresh each time it opens, so the choices never carry over from last time.
  return <Sheet outputs={outputs} first={adding.app} />
}

function Sheet({ outputs, first }: { outputs: MixerChannel[]; first: PickedApp | null }) {
  const setAdding = useAppStore(s => s.setAdding)
  const setStatus = useAppStore(s => s.setStatus)
  const apps = useDeviceStore(s => s.overview?.apps)
  const setAppChannel = useDeviceStore(s => s.setAppChannel)
  const busy = useDeviceStore(s => s.busy)
  const [app, setApp] = useState<PickedApp | null>(first)
  const [browsed, setBrowsed] = useState<PickedApp | null>(null)
  const [channel, setChannel] = useState<string | null>(null)

  // Adding means sending it somewhere: System is where everything already is.
  const faders = useMemo(() => outputs.filter(o => o.channel !== SYSTEM), [outputs])
  // The apps already making themselves known: running, using sound, and still on System.
  const quick = useMemo(() => {
    const running = (apps ?? []).filter(a => a.channel === SYSTEM && a.running).slice(0, QUICK_PICKS)
    const picks: PickedApp[] = running.map(a => ({ bundleId: a.bundleId, name: a.name, icon: a.icon }))
    return browsed && !picks.some(p => p.bundleId === browsed.bundleId) ? [browsed, ...picks] : picks
  }, [apps, browsed])

  const close = useCallback(() => setAdding(null), [setAdding])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && close()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [close])

  const browse = useCallback(async () => {
    try {
      const picked = await api.pickApp()
      if (!picked) return
      setBrowsed(picked)
      setApp(picked)
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) || NOT_AN_APP })
    }
  }, [setStatus])

  const add = useCallback(async () => {
    if (!app || !channel) return
    try {
      await setAppChannel(app.bundleId, app.name, channel)
      setStatus({ kind: 'ok', text: statusRouted(app.name, channel) })
      close()
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) })
    }
  }, [app, channel, setAppChannel, setStatus, close])

  const chosenFader = faders.find(f => f.channel === channel)

  return (
    <div className={scrim} onMouseDown={e => e.target === e.currentTarget && close()}>
      <div role="dialog" aria-modal="true" aria-labelledby="add-app-title" className={dialog}>
        <div className="flex items-center justify-between gap-3">
          <h2 id="add-app-title" className="text-title font-semibold">
            {ADD_APP_HEADING}
          </h2>
          <button type="button" className={btnIcon} onClick={close} aria-label={CLOSE} title={CLOSE}>
            <X className="size-4" strokeWidth={1.75} />
          </button>
        </div>

        <section className="flex flex-col gap-2">
          <span className={stepLabel}>{STEP_APP}</span>
          <div className="grid grid-cols-4 gap-1">
            {quick.map(p => (
              <button
                key={p.bundleId}
                type="button"
                className={`${tile} ${app?.bundleId === p.bundleId ? tileOn : ''}`}
                aria-pressed={app?.bundleId === p.bundleId}
                onClick={() => setApp(p)}
              >
                <AppIcon app={{ ...p, running: true }} size="size-9" />
                <span className="line-clamp-2 w-full text-caption leading-4 wrap-break-word">{p.name}</span>
              </button>
            ))}
            <button type="button" className={tile} onClick={() => void browse()} title={BROWSE_TITLE}>
              <span className="grid size-9 place-items-center rounded-control bg-raised text-ink-muted">
                <FolderOpen className="size-4.5" strokeWidth={1.75} />
              </span>
              <span className="text-caption leading-4 text-ink-muted">{BROWSE}</span>
            </button>
          </div>
          {quick.length === 0 && <p className={hint}>{NO_QUICK_PICKS}</p>}
        </section>

        <section className={`flex flex-col gap-2 transition-opacity ${app ? '' : 'opacity-40'}`}>
          <span className={stepLabel}>{STEP_FADER}</span>
          <div className="grid gap-1" style={{ gridTemplateColumns: `repeat(${Math.max(faders.length, 1)}, minmax(0, 1fr))` }}>
            {faders.map(o => (
              <button
                key={o.channel}
                type="button"
                disabled={!app}
                className={`${tile} ${channel === o.channel ? tileOn : ''}`}
                aria-pressed={channel === o.channel}
                onClick={() => setChannel(o.channel)}
              >
                <span className="w-full truncate text-body font-semibold">{o.faderName ?? o.channel}</span>
                <span className="w-full truncate text-caption text-ink-faint">
                  {faderChoice(o.fader)} · {o.channel}
                </span>
              </button>
            ))}
          </div>
        </section>

        <div className="flex items-center justify-between gap-3 pt-1">
          <span className={`${hint} min-w-0`}>{ADD_APP_HINT}</span>
          <div className="flex shrink-0 items-center gap-2">
            <button type="button" className={btnSecondary} onClick={close}>
              {CANCEL}
            </button>
            <button type="button" className={btnPrimary} disabled={busy || !app || !channel} onClick={() => void add()}>
              {app && chosenFader ? addTo(app.name, chosenFader.faderName ?? chosenFader.channel) : ADD}
            </button>
          </div>
        </div>
      </div>
    </div>
  )
}
