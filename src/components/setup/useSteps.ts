import { useCallback } from 'react'
import { errorMessage } from '../../lib/api'
import {
  CREATE,
  OPEN_MIXER,
  REPAIR,
  STEP_APP,
  STEP_APP_TODO,
  STEP_DEFAULTS,
  STEP_DEFAULTS_DONE,
  STEP_DEFAULTS_TODO,
  STEP_DEVICES,
  STEP_DEVICES_DONE,
  STEP_DEVICES_TODO,
  STEP_GOXLR,
  STEP_GOXLR_TODO,
  SYSTEM,
  USE_THEM,
  stepAppDone,
  stepGoxlrDone,
} from '../../lib/text'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore, useFixAction } from '../../stores/deviceStore'

export type StepState = 'done' | 'now' | 'later'

type Step = { title: string; line: string; done: boolean; action?: { label: string; run: () => void } }

/** What each step needs, read from the desk as it is now. */
export function useSteps() {
  const overview = useDeviceStore(s => s.overview)
  const fixAction = useFixAction()
  const createDevices = useDeviceStore(s => s.createDevices)
  const setUseDefaults = useDeviceStore(s => s.setUseDefaults)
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
  const steps: Step[] = [
    { title: STEP_GOXLR, line: goxlr ? stepGoxlrDone(goxlr, utilityOn) : STEP_GOXLR_TODO, done: goxlr !== null },
    {
      title: STEP_DEVICES,
      line: fixAction ? STEP_DEVICES_TODO : STEP_DEVICES_DONE,
      done: goxlr !== null && fixAction === null,
      action: { label: fixAction === 'repair' ? REPAIR : CREATE, run: attempt(createDevices) },
    },
    {
      title: STEP_DEFAULTS,
      line: overview?.status.defaultsAreOurs ? STEP_DEFAULTS_DONE : STEP_DEFAULTS_TODO,
      done: (overview?.useDefaults ?? false) && (overview?.status.defaultsAreOurs ?? false),
      action: { label: USE_THEM, run: attempt(() => setUseDefaults(true)) },
    },
    {
      title: STEP_APP,
      line: routed ? stepAppDone(routed.name, routed.channel) : STEP_APP_TODO,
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
