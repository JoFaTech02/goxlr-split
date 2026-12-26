import { CircleAlert, CircleCheck, Download, LoaderCircle, SlidersVertical, TriangleAlert, Unplug } from 'lucide-react'
import { useCallback, useState } from 'react'
import { api, errorMessage } from '../../lib/api'
import {
  ASLEEP,
  ASLEEP_HINT,
  DOWNLOAD_UTILITY,
  ENGINE_STOPPED,
  ENGINE_STOPPED_HINT,
  GOXLR_NOT_FOUND,
  GOXLR_UNPLUGGED_HINT,
  OPEN_UTILITY_NOW,
  RESTART_ENGINE,
  RESTART_UTILITY,
  RETRY,
  UTILITY_CLOSED,
  UTILITY_CLOSED_HINT,
  UTILITY_NOT_INSTALLED,
  UTILITY_NOT_INSTALLED_HINT,
  UTILITY_NO_MIXER,
  UTILITY_NO_MIXER_HINT,
  UTILITY_NOT_RESPONDING,
  UTILITY_NOT_RESPONDING_HINT,
  UTILITY_OPENED,
  UTILITY_OPENED_HINT,
  UTILITY_RESTARTING,
  UTILITY_RESTARTING_HINT,
  UTILITY_STARTING,
  UTILITY_STARTING_HINT,
  UTILITY_START_FAILED,
  UTILITY_START_FAILED_HINT,
  UTILITY_STILL_NOT_RESPONDING_HINT,
  WAKE,
} from '../../lib/text'
import { btnPrimary } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import type { BoardProblem } from '../../stores/deviceStore'
import { NoticeCard } from '../ui/NoticeCard'
import type { NoticeIcon } from '../ui/NoticeCard'
import { WakingMoon } from '../ui/WakingMoon'
import { WakeButton } from './WakeButton'

type Action = { label: string; run: () => Promise<void> }
type Notice = { icon: NoticeIcon; iconLook: string; title: string; text: string; action?: Action }

type NoticeKind = BoardProblem | 'asleep' | 'opened'

const startUtility = () => useDeviceStore.getState().startUtility()
const restartUtility = () => useDeviceStore.getState().restartUtility()

const NOTICES: Record<NoticeKind, Notice> = {
  unplugged: { icon: Unplug, iconLook: 'text-warning', title: GOXLR_NOT_FOUND, text: GOXLR_UNPLUGGED_HINT },
  engineStopped: {
    icon: CircleAlert,
    iconLook: 'text-danger',
    title: ENGINE_STOPPED,
    text: ENGINE_STOPPED_HINT,
    action: { label: RESTART_ENGINE, run: () => useDeviceStore.getState().restartEngine() },
  },
  starting: {
    icon: LoaderCircle,
    iconLook: 'animate-spin text-ink-muted',
    title: UTILITY_STARTING,
    text: UTILITY_STARTING_HINT,
  },
  restarting: {
    icon: LoaderCircle,
    iconLook: 'animate-spin text-ink-muted',
    title: UTILITY_RESTARTING,
    text: UTILITY_RESTARTING_HINT,
  },
  asleep: {
    icon: WakingMoon,
    iconLook: 'text-ink-muted',
    title: ASLEEP,
    text: ASLEEP_HINT,
    action: { label: WAKE, run: () => useDeviceStore.getState().setAsleep(false) },
  },
  opened: { icon: CircleCheck, iconLook: 'text-success', title: UTILITY_OPENED, text: UTILITY_OPENED_HINT },
  startFailed: {
    icon: CircleAlert,
    iconLook: 'text-danger',
    title: UTILITY_START_FAILED,
    text: UTILITY_START_FAILED_HINT,
    action: { label: RETRY, run: startUtility },
  },
  noMixer: {
    icon: TriangleAlert,
    iconLook: 'text-warning',
    title: UTILITY_NO_MIXER,
    text: UTILITY_NO_MIXER_HINT,
    action: { label: RESTART_UTILITY, run: restartUtility },
  },
  notResponding: {
    icon: CircleAlert,
    iconLook: 'text-danger',
    title: UTILITY_NOT_RESPONDING,
    text: UTILITY_NOT_RESPONDING_HINT,
    action: { label: RESTART_UTILITY, run: restartUtility },
  },
  stillNotResponding: {
    icon: CircleAlert,
    iconLook: 'text-danger',
    title: UTILITY_NOT_RESPONDING,
    text: UTILITY_STILL_NOT_RESPONDING_HINT,
    action: { label: RESTART_UTILITY, run: restartUtility },
  },
  closed: {
    icon: SlidersVertical,
    iconLook: 'text-warning',
    title: UTILITY_CLOSED,
    text: UTILITY_CLOSED_HINT,
    action: { label: OPEN_UTILITY_NOW, run: startUtility },
  },
  notInstalled: {
    icon: Download,
    iconLook: 'text-warning',
    title: UTILITY_NOT_INSTALLED,
    text: UTILITY_NOT_INSTALLED_HINT,
    action: { label: DOWNLOAD_UTILITY, run: () => api.downloadUtility() },
  },
}

/** Over the dimmed board while something is wrong or the desk sleeps, so faders at 0 are not
 *  mistaken for a quiet desk.
 *  Always there, so it can fade out as well as in. */
export function BoardNotice({ kind }: { kind: NoticeKind | null }) {
  const busy = useDeviceStore(s => s.busy)
  // Still so while the card fades out, or it would go back to "Wake" on its way.
  const up = useDeviceStore(s => s.waking || !s.overview?.asleep)
  const setStatus = useAppStore(s => s.setStatus)
  // Keeps its words while it fades out.
  const [last, setLast] = useState<NoticeKind>(kind ?? 'unplugged')
  if (kind !== null && kind !== last) setLast(kind)
  const { action, ...notice } = NOTICES[kind ?? last]
  const shown = kind !== null
  const waking = (kind ?? last) === 'asleep' && up

  const act = useCallback(() => {
    action?.run().catch((e: unknown) => setStatus({ kind: 'error', text: errorMessage(e) }))
  }, [action, setStatus])

  return (
    <div
      role="status"
      aria-hidden={!shown}
      inert={!shown}
      className={`absolute inset-0 flex items-center justify-center p-6 transition-opacity ease-out ${shown ? 'opacity-100 delay-100 duration-300' : 'pointer-events-none opacity-0 duration-200'}`}
    >
      <div
        className={`max-w-full transition-transform ease-out ${shown ? 'translate-y-0 scale-100 delay-100 duration-300' : 'translate-y-1 scale-[0.98] duration-200'}`}
      >
        <NoticeCard {...notice}>
          {action &&
            (action.label === WAKE ? (
              <WakeButton waking={waking} busy={busy} onClick={act} />
            ) : (
              <button type="button" className={btnPrimary} onClick={act} disabled={busy}>
                {action.label}
              </button>
            ))}
        </NoticeCard>
      </div>
    </div>
  )
}
