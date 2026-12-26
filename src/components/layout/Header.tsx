import { LoaderCircle, Moon, Plus, Sun } from 'lucide-react'
import { useCallback, useState } from 'react'
import { errorMessage } from '../../lib/api'
import {
  ADD_APP,
  CREATE,
  GOXLR_NOT_FOUND,
  REPAIR,
  SLEEP,
  SLEEPING,
  SLEEP_NO_PROFILE_TITLE,
  SLEEP_TITLE,
  STATUS_CREATED,
  STATUS_REPAIRED,
  VIEW_MIXER,
  VIEW_SETUP,
  WAKE,
  WAKING,
  WAKE_TITLE,
  goxlrAsleep,
  goxlrConnected,
} from '../../lib/text'
import { btnPrimarySmall, btnSecondarySmall, pill } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import type { View } from '../../stores/appStore'
import { useDeviceStore, useFixAction } from '../../stores/deviceStore'
import { Segmented } from '../ui/Segmented'

const VIEWS: { id: View; label: string }[] = [
  { id: 'mixer', label: VIEW_MIXER },
  { id: 'setup', label: VIEW_SETUP },
]

export function Header() {
  const goxlr = useDeviceStore(s => s.overview?.status.goxlr ?? null)
  const loaded = useDeviceStore(s => s.overview !== null)
  const busy = useDeviceStore(s => s.busy)
  const createDevices = useDeviceStore(s => s.createDevices)
  const asleep = useDeviceStore(s => s.overview?.asleep ?? false)
  const canSleep = useDeviceStore(s => s.overview?.canSleep ?? false)
  const setAsleep = useDeviceStore(s => s.setAsleep)
  const view = useAppStore(s => s.view)
  const setView = useAppStore(s => s.setView)
  const setStatus = useAppStore(s => s.setStatus)
  const setAdding = useAppStore(s => s.setAdding)
  const fixAction = useFixAction()

  // The popup first, the app inside it: one place for the whole job.
  const add = useCallback(() => {
    setView('mixer')
    setAdding({ app: null })
  }, [setAdding, setView])

  const fix = useCallback(async () => {
    const done = fixAction === 'repair' ? STATUS_REPAIRED : STATUS_CREATED
    try {
      await createDevices()
      setStatus({ kind: 'ok', text: done })
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) })
    }
  }, [fixAction, createDevices, setStatus])

  // Going to sleep takes a few seconds while the faders come down one by one. The button says
  // so the whole time, instead of looking stuck.
  const [pressed, setPressed] = useState<'sleep' | 'wake' | null>(null)
  // Wake can also be pressed on the card over the mixer.
  const waking = useDeviceStore(s => s.waking)
  const switching = waking ? 'wake' : pressed
  const switchSleep = useCallback(async () => {
    if (switching) return
    setPressed(asleep ? 'wake' : 'sleep')
    try {
      await setAsleep(!asleep)
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) })
    } finally {
      setPressed(null)
    }
  }, [asleep, switching, setAsleep, setStatus])

  return (
    <header
      data-tauri-drag-region
      // The window buttons are placed in the middle of this 44px bar (tauri.conf.json), so
      // everything here centres on the same line.
      className="flex h-11 shrink-0 items-center gap-3 border-b border-edge bg-bar pr-4 pl-[92px]"
    >
      {loaded && (
        <span data-tauri-drag-region className={pill} role="status">
          {goxlr && asleep ? (
            <Moon className="size-3.5 shrink-0 text-ink-muted" strokeWidth={2} />
          ) : (
            <span className={`size-2 shrink-0 rounded-full ${goxlr ? 'bg-success' : 'bg-warning'}`} />
          )}
          <span data-tauri-drag-region className="truncate">
            {goxlr ? (asleep ? goxlrAsleep(goxlr) : goxlrConnected(goxlr)) : GOXLR_NOT_FOUND}
          </span>
        </span>
      )}
      <div data-tauri-drag-region className="ml-auto flex shrink-0 items-center gap-2">
        {fixAction && (
          <button type="button" className={btnPrimarySmall} onClick={fix} disabled={busy}>
            {fixAction === 'repair' ? REPAIR : CREATE}
          </button>
        )}
        {goxlr && (
          <button
            type="button"
            className={btnSecondarySmall}
            onClick={switchSleep}
            disabled={!switching && (busy || (!canSleep && !asleep))}
            aria-busy={switching !== null}
            title={asleep ? WAKE_TITLE : canSleep ? SLEEP_TITLE : SLEEP_NO_PROFILE_TITLE}
          >
            {switching ? (
              <LoaderCircle className="size-3.5 animate-spin" strokeWidth={2} />
            ) : asleep ? (
              <Sun className="size-3.5" strokeWidth={2} />
            ) : (
              <Moon className="size-3.5" strokeWidth={2} />
            )}
            {switching === 'sleep' ? SLEEPING : switching === 'wake' ? WAKING : asleep ? WAKE : SLEEP}
          </button>
        )}
        {goxlr && (
          <button type="button" className={btnSecondarySmall} onClick={add}>
            <Plus className="size-3.5" strokeWidth={2} />
            {ADD_APP}
          </button>
        )}
        <Segmented
          label="View"
          strong
          options={VIEWS.map(v => v.label)}
          value={VIEWS.find(v => v.id === view)?.label ?? VIEW_MIXER}
          onChange={label => setView(VIEWS.find(v => v.label === label)?.id ?? 'mixer')}
        />
      </div>
    </header>
  )
}
