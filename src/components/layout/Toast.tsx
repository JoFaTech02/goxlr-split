import { X } from 'lucide-react'
import { useEffect } from 'react'
import { useAppStore } from '../../stores/appStore'
import { btnIcon, btnPrimarySmall, btnSecondarySmall } from '../../lib/ui'
import { Mark } from '../ui/Mark'

/** A confirmation is read in a glance, longer when it offers Undo. An error stays until closed or replaced. */
const OK_MS = 2500
const OK_WITH_ACTION_MS = 6000

/** A card in the top right, under the bar, like a Mac notification. It covers no fader's apps. */
export function Toast() {
  const status = useAppStore(s => s.status)
  const setStatus = useAppStore(s => s.setStatus)

  useEffect(() => {
    if (status?.kind !== 'ok') return
    const timer = window.setTimeout(() => setStatus(null), status.action ? OK_WITH_ACTION_MS : OK_MS)
    return () => window.clearTimeout(timer)
  }, [status, setStatus])

  if (!status) return null
  const error = status.kind === 'error'
  return (
    <div
      role={error ? 'alert' : 'status'}
      className="toast-in absolute top-14 right-4 z-10 flex w-[340px] max-w-[calc(100%-2rem)] items-center gap-3 rounded-dialog border border-edge bg-solid py-3 pr-3 pl-3.5 shadow-float"
    >
      <Mark kind={error ? 'error' : 'done'} size="lg" />
      <p className="line-clamp-3 min-w-0 flex-1 text-body font-medium wrap-break-word select-text">{status.text}</p>
      {status.action && (
        <button
          type="button"
          className={`${error ? btnPrimarySmall : btnSecondarySmall} shrink-0`}
          onClick={() => {
            status.action?.run()
            setStatus(null)
          }}
        >
          {status.action.label}
        </button>
      )}
      {error && !status.action && (
        <button type="button" className={btnIcon} aria-label="Close" onClick={() => setStatus(null)}>
          <X className="size-4" strokeWidth={1.75} />
        </button>
      )}
    </div>
  )
}
