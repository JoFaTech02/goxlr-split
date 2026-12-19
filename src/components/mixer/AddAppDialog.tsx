import { ChevronLeft, FolderOpen } from 'lucide-react'
import { useCallback, useEffect, useMemo, useState } from 'react'
import { api, errorMessage } from '../../lib/api'
import {
  ADD_APP_HEADING,
  ADD_APP_HINT,
  ADD_APP_TITLE,
  BACK,
  BROWSE,
  BROWSE_TITLE,
  CANCEL,
  NOT_AN_APP,
  NO_QUICK_PICKS,
  SYSTEM,
  WHICH_APP,
  faderChoice,
  statusRouted,
  UNDO,
} from '../../lib/text'
import type { MixerChannel, PickedApp } from '../../lib/types'
import { btnIcon, btnSecondary, choice, dialog, hint, scrim } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import { AppIcon } from './AppChip'

/** How many running apps are offered as one-click picks. More than this is a list, not a choice. */
const QUICK_PICKS = 8

/** Add an app, one question at a time: which app, then which fader. */
export function AddAppDialog({ outputs }: { outputs: MixerChannel[] }) {
  const adding = useAppStore(s => s.adding)
  if (!adding) return null
  // Mounted fresh each time it opens, so the choice never carries over from last time.
  return <Sheet outputs={outputs} first={adding.app} />
}

function Sheet({ outputs, first }: { outputs: MixerChannel[]; first: PickedApp | null }) {
  const setAdding = useAppStore(s => s.setAdding)
  const setStatus = useAppStore(s => s.setStatus)
  const apps = useDeviceStore(s => s.overview?.apps)
  const setAppChannel = useDeviceStore(s => s.setAppChannel)
  const busy = useDeviceStore(s => s.busy)
  const [app, setApp] = useState<PickedApp | null>(first)

  // Adding means sending it somewhere: System is where everything already is.
  const faders = useMemo(() => outputs.filter(o => o.channel !== SYSTEM), [outputs])
  // The apps already making themselves known: running, using sound, and still on System.
  const quick = useMemo<PickedApp[]>(
    () =>
      (apps ?? [])
        .filter(a => a.channel === SYSTEM && a.running)
        .slice(0, QUICK_PICKS)
        .map(a => ({ bundleId: a.bundleId, name: a.name, icon: a.icon })),
    [apps],
  )

  const close = useCallback(() => setAdding(null), [setAdding])

  useEffect(() => {
    const onKey = (e: KeyboardEvent) => e.key === 'Escape' && close()
    window.addEventListener('keydown', onKey)
    return () => window.removeEventListener('keydown', onKey)
  }, [close])

  const browse = useCallback(async () => {
    try {
      const picked = await api.pickApp()
      if (picked) setApp(picked)
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) || NOT_AN_APP })
    }
  }, [setStatus])

  const choose = useCallback(
    async (channel: string) => {
      if (!app) return
      try {
        await setAppChannel(app.bundleId, app.name, channel)
        setStatus({
          kind: 'ok',
          text: statusRouted(app.name, channel),
          action: {
            label: UNDO,
            run: () => void setAppChannel(app.bundleId, app.name, SYSTEM).catch(e => setStatus({ kind: 'error', text: errorMessage(e) })),
          },
        })
        close()
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [app, setAppChannel, setStatus, close],
  )

  return (
    <div className={scrim} onMouseDown={e => e.target === e.currentTarget && close()}>
      <div role="dialog" aria-modal="true" aria-labelledby="add-app-title" className={dialog}>
        {app ? (
          <>
            <div className="flex items-center gap-3">
              <button type="button" className={btnIcon} onClick={() => setApp(null)} aria-label={BACK} title={BACK}>
                <ChevronLeft className="size-4" strokeWidth={1.75} />
              </button>
              <AppIcon app={{ ...app, running: true }} size="size-9" />
              <div className="flex min-w-0 flex-col">
                <span className="truncate text-title font-semibold">{app.name}</span>
                <span id="add-app-title" className="text-body text-ink-muted">
                  {ADD_APP_TITLE}
                </span>
              </div>
            </div>
            <div className="flex flex-col gap-1.5">
              {faders.map(o => (
                <button key={o.channel} type="button" className={choice} disabled={busy} onClick={() => void choose(o.channel)}>
                  <span className="min-w-0 flex-1 truncate text-body font-medium">{o.faderName ?? o.channel}</span>
                  <span className="shrink-0 text-caption text-ink-muted">
                    {faderChoice(o.fader)}
                    {o.faderName && o.faderName !== o.channel ? ` · ${o.channel}` : ''}
                  </span>
                </button>
              ))}
            </div>
            <div className="flex items-center justify-between gap-3">
              <span className={`${hint} min-w-0`}>{ADD_APP_HINT}</span>
              <button type="button" className={btnSecondary} onClick={close}>
                {CANCEL}
              </button>
            </div>
          </>
        ) : (
          <>
            <div className="flex flex-col">
              <h2 id="add-app-title" className="text-title font-semibold">
                {ADD_APP_HEADING}
              </h2>
              <span className="text-body text-ink-muted">{WHICH_APP}</span>
            </div>
            {quick.length > 0 ? (
              <div className="-mr-2 flex max-h-56 flex-col gap-1.5 overflow-y-auto pr-2">
                {quick.map(p => (
                  <button key={p.bundleId} type="button" className={`${choice} shrink-0`} onClick={() => setApp(p)}>
                    <AppIcon app={{ ...p, running: true }} size="size-7" />
                    <span className="min-w-0 flex-1 truncate text-body font-medium">{p.name}</span>
                  </button>
                ))}
              </div>
            ) : (
              <p className={hint}>{NO_QUICK_PICKS}</p>
            )}
            <div className="flex items-center justify-between gap-3">
              <button type="button" className={btnSecondary} onClick={() => void browse()} title={BROWSE_TITLE}>
                <FolderOpen className="size-4" strokeWidth={1.75} />
                {BROWSE}
              </button>
              <button type="button" className={btnSecondary} onClick={close}>
                {CANCEL}
              </button>
            </div>
          </>
        )}
      </div>
    </div>
  )
}
