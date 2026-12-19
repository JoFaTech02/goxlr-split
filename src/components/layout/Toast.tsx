import { Check, CircleAlert } from 'lucide-react'
import { useEffect } from 'react'
import { useAppStore } from '../../stores/appStore'

/** A confirmation is read in a glance. An error stays until the next action replaces it. */
const OK_MS = 2500

export function Toast() {
  const status = useAppStore(s => s.status)
  const setStatus = useAppStore(s => s.setStatus)

  useEffect(() => {
    if (status?.kind !== 'ok') return
    const timer = window.setTimeout(() => setStatus(null), OK_MS)
    return () => window.clearTimeout(timer)
  }, [status, setStatus])

  if (!status) return null
  // In the empty middle of the top bar, level with the status pill. It used to float over the
  // bottom of the cards, where it covered the very thing that had just changed.
  return (
    <div className="pointer-events-none absolute inset-x-0 top-2.5 z-10 flex justify-center px-40">
      <div
        role="status"
        title={status.text}
        className={`pointer-events-auto flex min-h-6 max-w-full items-center gap-1.5 rounded-full bg-solid px-2.5 py-0.5 text-caption font-medium shadow-float select-text ${status.kind === 'ok' ? 'text-ink' : 'text-danger'}`}
      >
        {status.kind === 'ok' ? (
          <Check className="size-3.5 shrink-0 text-success" strokeWidth={2.25} />
        ) : (
          <CircleAlert className="size-3.5 shrink-0" strokeWidth={2} />
        )}
        <span className={status.kind === 'ok' ? 'truncate' : 'line-clamp-2 wrap-break-word'}>{status.text}</span>
      </div>
    </div>
  )
}
