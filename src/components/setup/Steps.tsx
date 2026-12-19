import { FINISH, SETUP_LEAD, SETUP_TITLE } from '../../lib/text'
import { btnPrimary, btnSecondary } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import { Mark } from '../ui/Mark'
import { type StepState, useSteps } from './useSteps'

/** The first-time setup: one step open at a time, the ones behind it ticked off. */
export function Steps() {
  const steps = useSteps()
  const busy = useDeviceStore(s => s.busy)
  const setSetupAgain = useAppStore(s => s.setSetupAgain)
  const current = steps.findIndex(s => !s.done)

  return (
    <div className="flex max-w-[620px] flex-col px-6 py-2 select-text">
      <h1 className="text-heading font-semibold">{SETUP_TITLE}</h1>
      <p className="mt-1 mb-5 text-body text-ink-muted">{SETUP_LEAD}</p>
      <ol className="flex flex-col">
        {steps.map((step, i) => {
          const state: StepState = step.done ? 'done' : i === current ? 'now' : 'later'
          return (
            <li key={step.title} className="flex gap-3.5">
              <div className={`flex flex-col items-center ${state === 'now' ? 'pt-3.5' : 'pt-1'}`}>
                <StepMark state={state} n={i + 1} />
                {i < steps.length - 1 && (
                  <span aria-hidden="true" className={`my-1 min-h-3.5 w-0.5 flex-1 ${state === 'done' ? 'bg-success' : 'bg-line'}`} />
                )}
              </div>
              <div
                className={`flex min-w-0 flex-1 items-center gap-3 ${state === 'now' ? 'mb-3 rounded-panel border border-edge bg-surface px-3.5 py-3' : 'px-3.5 pt-1 pb-3'}`}
              >
                <div className="min-w-0 flex-1">
                  <p className={`text-body font-semibold ${state === 'later' ? 'text-ink-faint' : 'text-ink'}`}>{step.title}</p>
                  <p className={`text-caption ${state === 'done' ? 'text-success-ink' : 'text-ink-muted'}`}>{step.line}</p>
                </div>
                {state === 'now' && step.action && (
                  <button type="button" className={`${btnPrimary} shrink-0`} disabled={busy} onClick={step.action.run}>
                    {step.action.label}
                  </button>
                )}
              </div>
            </li>
          )
        })}
      </ol>
      {current === -1 && (
        <button type="button" className={`${btnSecondary} mt-2 self-start`} onClick={() => setSetupAgain(false)}>
          {FINISH}
        </button>
      )}
    </div>
  )
}

function StepMark({ state, n }: { state: StepState; n: number }) {
  if (state === 'done') return <Mark kind="done" />
  return (
    <span
      className={`grid size-6 shrink-0 place-items-center rounded-full text-caption font-bold ${state === 'now' ? 'border-2 border-ink text-ink' : 'border-[1.5px] border-switch-off text-ink-faint'}`}
    >
      {n}
    </span>
  )
}
