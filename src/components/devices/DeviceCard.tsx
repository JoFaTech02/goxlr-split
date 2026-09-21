import { Check, TriangleAlert } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { errorMessage } from '../../lib/api'
import {
  DEVICES,
  DEVICES_HINT,
  DEVICES_OFFLINE,
  DEVICES_PROBLEM,
  DEVICES_READY,
  REMOVE,
  STATUS_REMOVED,
  deviceTitle,
  devicesNeedAttention,
  removeConfirm,
} from '../../lib/text'
import { btnDangerSmall, btnGhostSmall, chip, chipProblem, dimmed, hint, panel } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useConnected, useDeviceStore, useExistingCount } from '../../stores/deviceStore'
import { Card } from '../ui/Card'

/** How long the button keeps asking before it goes back to normal. */
const CONFIRM_MS = 4000

/** One line when all is well. The devices are only named when one of them needs attention. */
export function DeviceCard() {
  const connected = useConnected()
  const devices = useDeviceStore(s => s.overview?.status.devices)
  const goxlr = useDeviceStore(s => s.overview?.status.goxlr ?? null)
  const problems = devices?.filter(d => d.state !== 'ok' && d.state !== 'offline') ?? []
  const allGood = connected && problems.length === 0

  return (
    <Card title={DEVICES}>
      <div className={`${panel} flex flex-col gap-2.5 px-3 py-2.5 ${connected ? '' : dimmed}`}>
        <div className="flex items-center gap-2.5">
          {allGood ? (
            <Check className="size-4 shrink-0 text-success" strokeWidth={2} />
          ) : (
            <TriangleAlert className="size-4 shrink-0 text-warning" strokeWidth={1.75} />
          )}
          <span className="min-w-0 flex-1 text-body font-medium">
            {!connected ? DEVICES_OFFLINE : allGood ? DEVICES_READY : devicesNeedAttention(problems.length)}
          </span>
          <RemoveButton />
        </div>
        {problems.length > 0 && (
          <div className="flex flex-wrap items-center gap-1.5">
            <span className="text-caption text-ink-muted">{DEVICES_PROBLEM}</span>
            {problems.map(d => (
              <span key={d.label} className={`${chip} ${chipProblem}`} title={deviceTitle(d, goxlr)}>
                {d.label}
              </span>
            ))}
          </div>
        )}
      </div>
      <p className={`${hint} px-1`}>{DEVICES_HINT}</p>
    </Card>
  )
}

function RemoveButton() {
  const busy = useDeviceStore(s => s.busy)
  const removeDevices = useDeviceStore(s => s.removeDevices)
  const setStatus = useAppStore(s => s.setStatus)
  const existing = useExistingCount()
  const [confirming, setConfirming] = useState(false)
  const timer = useRef<number | undefined>(undefined)

  useEffect(() => () => window.clearTimeout(timer.current), [])

  const remove = useCallback(async () => {
    window.clearTimeout(timer.current)
    if (!confirming) {
      setConfirming(true)
      timer.current = window.setTimeout(() => setConfirming(false), CONFIRM_MS)
      return
    }
    setConfirming(false)
    try {
      await removeDevices()
      setStatus({ kind: 'ok', text: STATUS_REMOVED })
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) })
    }
  }, [confirming, removeDevices, setStatus])

  if (existing === 0) return null
  return (
    <button
      type="button"
      className={`${confirming ? btnDangerSmall : btnGhostSmall} shrink-0`}
      onClick={remove}
      disabled={busy}
    >
      {confirming ? removeConfirm(existing) : REMOVE}
    </button>
  )
}
