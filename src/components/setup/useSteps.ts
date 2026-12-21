import { useCallback } from 'react'
import { errorMessage } from '../../lib/api'
import {
  ADD_MIC,
  UPDATE_MIC,
  CREATE,
  OPEN_MIXER,
  REPAIR,
  STEP_APP,
  STEP_APP_TODO,
  STEP_DEFAULTS,
  STEP_DEFAULTS_TODO,
  STEP_DEVICES,
  STEP_DEVICES_TODO,
  STEP_GOXLR,
  STEP_GOXLR_TODO,
  STEP_GOXLR_UTILITY,
  STEP_MIC,
  STEP_MIC_OUTDATED,
  STEP_MIC_TODO,
  SYSTEM,
  USE_THEM,
} from '../../lib/text'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore, useFixAction } from '../../stores/deviceStore'

export type StepState = 'done' | 'now' | 'later'

/** `line` explains an open step. A finished one keeps it only where it still reads true. */
type Step = { title: string; line?: string; done: boolean; action?: { label: string; run: () => void } }

/** What each step needs, read from the desk as it is now. */
export function useSteps() {
  const overview = useDeviceStore(s => s.overview)
  const fixAction = useFixAction()
  const createDevices = useDeviceStore(s => s.createDevices)
  const setUseDefaults = useDeviceStore(s => s.setUseDefaults)
  const installMicDriver = useDeviceStore(s => s.installMicDriver)
  const setStatus = useAppStore(s => s.setStatus)
  const setView = useAppStore(s => s.setView)
  const setAdding = useAppStore(s => s.setAdding)

  const attempt = useCallback(
    (change: () => Promise<void>) => () => {
      change().catch(e => setStatus({ kind: 'error', text: errorMessage(e) }))
    },
    [setStatus],
  )

  const goxlr = overview?.status.goxlr ?? null
  const utilityOn = overview?.mixer.some(c => c.fader !== null) ?? false
  const routed = overview?.apps.find(a => a.channel !== SYSTEM)
  const micDriver = overview?.micDriver ?? 'missing'
  const steps: Step[] = [
    { title: STEP_GOXLR, line: goxlr === null ? STEP_GOXLR_TODO : utilityOn ? undefined : STEP_GOXLR_UTILITY, done: goxlr !== null },
    {
      title: STEP_DEVICES,
      line: STEP_DEVICES_TODO,
      done: goxlr !== null && fixAction === null,
      action: { label: fixAction === 'repair' ? REPAIR : CREATE, run: attempt(createDevices) },
    },
    {
      title: STEP_MIC,
      line: micDriver === 'ready' ? undefined : micDriver === 'outdated' ? STEP_MIC_OUTDATED : STEP_MIC_TODO,
      done: micDriver === 'ready',
      action: { label: micDriver === 'outdated' ? UPDATE_MIC : ADD_MIC, run: attempt(installMicDriver) },
    },
    {
      title: STEP_DEFAULTS,
      line: STEP_DEFAULTS_TODO,
      done: (overview?.useDefaults ?? false) && (overview?.status.defaultsAreOurs ?? false),
      action: { label: USE_THEM, run: attempt(() => setUseDefaults(true)) },
    },
    {
      title: STEP_APP,
      line: routed ? undefined : STEP_APP_TODO,
      done: routed !== undefined,
      action: {
        label: OPEN_MIXER,
        run: () => {
          setView('mixer')
          setAdding({ app: null })
        },
      },
    },
  ]
  return steps
}
