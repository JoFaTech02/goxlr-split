import { Play } from 'lucide-react'
import { useCallback, useState } from 'react'
import { api, errorMessage } from '../../lib/api'
import { RUN_SHOW, SHOW, SHOW_HINT, SHOW_RUNNING, STATUS_SHOW_DONE } from '../../lib/text'
import { btnSecondary, panel } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import { Card } from '../ui/Card'

export function ShowCard() {
  const utilityOn = useDeviceStore(s => s.overview?.mixer.some(c => c.fader !== null) ?? false)
  const setStatus = useAppStore(s => s.setStatus)
  const setView = useAppStore(s => s.setView)
  const [running, setRunning] = useState(false)

  const run = useCallback(async () => {
    setRunning(true)
    // The board is where it can be watched.
    setView('mixer')
    try {
      await api.runShow()
      setStatus({ kind: 'ok', text: STATUS_SHOW_DONE })
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) })
    } finally {
      setRunning(false)
    }
  }, [setStatus, setView])

  return (
    <Card title={SHOW}>
      <div className={`${panel} flex items-center gap-4 px-3 py-2.5`}>
        <p className="min-w-0 flex-1 text-body text-ink-muted">{SHOW_HINT}</p>
        <button type="button" className={`${btnSecondary} shrink-0`} onClick={run} disabled={running || !utilityOn}>
          <Play className="size-3.5" strokeWidth={2} />
          {running ? SHOW_RUNNING : RUN_SHOW}
        </button>
      </div>
    </Card>
  )
}
