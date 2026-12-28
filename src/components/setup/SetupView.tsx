import { Play, TriangleAlert } from 'lucide-react'
import { type ReactNode, useCallback, useEffect, useRef, useState } from 'react'
import { api, errorMessage } from '../../lib/api'
import {
  DEFAULTS,
  DEFAULTS_HINT,
  DESIGN,
  DEVICES_PROBLEM,
  GROUP_APP,
  GROUP_APPS,
  GROUP_DEVICES,
  KEEP,
  KEEP_HINT,
  LIVE_LEVELS,
  LIVE_LEVELS_HINT,
  LOGIN,
  LOGIN_HINT,
  OPEN_UTILITY,
  OPEN_UTILITY_HINT,
  SLEEP_WITH_MAC,
  SLEEP_WITH_MAC_HINT,
  MIC_DRIVER,
  MIC_DRIVER_ADD,
  MIC_DRIVER_OFF_HINT,
  MIC_DRIVER_ON_HINT,
  MIC_DRIVER_OUTDATED_HINT,
  MIC_DRIVER_REMOVE_CONFIRM,
  MIC_DRIVER_UPDATE,
  PLACE_NAMES,
  QUIET,
  QUIET_HINT,
  REMOVE,
  REMOVE_TITLE,
  RUN_SHOW,
  SETUP_AGAIN,
  SETUP_OK,
  SHOW,
  SHOW_HINT,
  SHOW_IN,
  SHOW_IN_HINT,
  SHOW_RUNNING,
  STATUS_REMOVED,
  STATUS_SHOW_DONE,
  SUGGEST,
  SUGGEST_HINT,
  THEME,
  THEME_NAMES,
  UTILITY,
  UTILITY_HINT,
  UTILITY_OPEN,
  UTILITY_OPEN_TITLE,
  defaultsNow,
  deviceTitle,
  devicesNeedAttention,
  removeConfirm,
  removeHint,
  setupOkLine,
} from '../../lib/text'
import type { MicDriverState, Place, Theme } from '../../lib/types'
import { btnDangerSmall, btnRemoveSmall, btnRestart, btnSecondarySmall, chip, chipProblem, hint, panel } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore, useExistingCount, useProblem, useUtilityOn } from '../../stores/deviceStore'
import { Mark } from '../ui/Mark'
import { Segmented } from '../ui/Segmented'
import { Switch } from '../ui/Switch'
import { Steps } from './Steps'
import { useSteps } from './useSteps'

const THEMES = Object.keys(THEME_NAMES) as Theme[]
const PLACES = Object.keys(PLACE_NAMES) as Place[]
/** How long Remove keeps asking before it goes back to normal. */
const CONFIRM_MS = 4000
const MIC_DRIVER_HINTS: Record<MicDriverState, string> = {
  missing: MIC_DRIVER_OFF_HINT,
  outdated: MIC_DRIVER_OUTDATED_HINT,
  ready: MIC_DRIVER_ON_HINT,
}

/** Set once every step has been done. After that, an unplugged GoXLR or another mic picked on
 *  purpose is not an unfinished setup: Setup keeps showing the settings. */
const FINISHED_KEY = 'setupFinished'

/** The mixer has the card that says what is wrong, so a problem that comes up here opens it. Only
 *  then: with the problem known, Setup can be opened again and stays. */
function useShowProblem(inSteps: boolean) {
  const problem = useProblem()
  const setView = useAppStore(s => s.setView)
  const last = useRef(problem)
  useEffect(() => {
    if (problem === last.current) return
    last.current = problem
    // The steps ask for the GoXLR themselves, and a Utility on its way up is soon there.
    const comingUp = problem === 'starting' || problem === 'restarting'
    if (problem !== null && !comingUp && !inSteps) setView('mixer')
  }, [problem, inSteps, setView])
}

/** Setup: the steps until they have all been done once, then one status line and the settings. */
export function SetupView() {
  const steps = useSteps()
  const again = useAppStore(s => s.setupAgain)
  const allDone = steps.every(s => s.done)
  const [finished, setFinished] = useState(() => localStorage.getItem(FINISHED_KEY) === '1')
  // An app already on a fader means setup was gone through, even before this was remembered.
  if ((allDone || steps.at(-1)?.done === true) && !finished) {
    localStorage.setItem(FINISHED_KEY, '1')
    setFinished(true)
  }
  const showSteps = again || (!finished && !allDone)
  useShowProblem(showSteps)

  return (
    <div className="-m-4 min-h-0 flex-1 overflow-y-auto p-4 [scrollbar-gutter:stable]">
      {showSteps ? (
        <Steps />
      ) : (
        <div className="flex flex-col gap-5">
          <StatusCard />
          <div className="grid grid-cols-2 items-start gap-4 max-[780px]:grid-cols-1">
            <div className="flex flex-col gap-4">
              <DeviceGroup />
              <AppsGroup />
            </div>
            <div className="flex flex-col gap-4">
              <AppGroup />
              <DesignGroup />
              <ShowGroup />
            </div>
          </div>
        </div>
      )}
    </div>
  )
}

function StatusCard() {
  const devices = useDeviceStore(s => s.overview?.status.devices ?? [])
  const goxlr = useDeviceStore(s => s.overview?.status.goxlr ?? null)
  const setSetupAgain = useAppStore(s => s.setSetupAgain)
  const problems = devices.filter(d => d.state !== 'ok' && d.state !== 'offline')
  const healthy = devices.length - problems.length

  return (
    <div className={`${panel} flex items-center gap-3 px-4 py-3.5`}>
      {problems.length === 0 ? (
        <Mark kind="done" size="lg" />
      ) : (
        <TriangleAlert className="size-6 shrink-0 text-warning" strokeWidth={1.75} />
      )}
      <div className="min-w-0 flex-1">
        <p className="text-body font-semibold">{problems.length === 0 ? SETUP_OK : devicesNeedAttention(problems.length)}</p>
        {problems.length === 0 ? (
          <p className="text-caption text-ink-muted">{setupOkLine(healthy)}</p>
        ) : (
          <div className="mt-1 flex flex-wrap items-center gap-1.5">
            <span className="text-caption text-ink-muted">{DEVICES_PROBLEM}</span>
            {problems.map(d => (
              <span key={d.label} className={`${chip} ${chipProblem}`} title={deviceTitle(d, goxlr)}>
                {d.label}
              </span>
            ))}
          </div>
        )}
      </div>
      <button type="button" className={`${btnRestart} shrink-0`} onClick={() => setSetupAgain(true)}>
        {SETUP_AGAIN}
      </button>
    </div>
  )
}

function Group({ title, children }: { title: string; children: ReactNode }) {
  return (
    <section className="flex flex-col gap-1.5">
      <h2 className="px-1 text-body font-semibold">{title}</h2>
      <div className={`${panel} divide-y divide-line`}>{children}</div>
    </section>
  )
}

function Row({ id, title, description, children }: { id: string; title: string; description?: string; children: ReactNode }) {
  return (
    <div className="flex items-center gap-4 px-3.5 py-2.5">
      <div className="flex min-w-0 flex-1 flex-col">
        <span id={`${id}-label`} className="text-body font-medium">
          {title}
        </span>
        {description && <span className={hint}>{description}</span>}
      </div>
      {children}
    </div>
  )
}

/** Saves one change and shows what went wrong, if anything did. */
function useSave() {
  const setStatus = useAppStore(s => s.setStatus)
  return useCallback(
    async (change: () => Promise<void>) => {
      try {
        await change()
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [setStatus],
  )
}

function DeviceGroup() {
  const keepDevices = useDeviceStore(s => s.overview?.keepDevices ?? false)
  const useDefaults = useDeviceStore(s => s.overview?.useDefaults ?? false)
  const defaultOutput = useDeviceStore(s => s.overview?.status.defaultOutput ?? null)
  const defaultInput = useDeviceStore(s => s.overview?.status.defaultInput ?? null)
  const defaultsAreOurs = useDeviceStore(s => s.overview?.status.defaultsAreOurs ?? false)
  const busy = useDeviceStore(s => s.busy)
  const setKeepDevices = useDeviceStore(s => s.setKeepDevices)
  const setUseDefaults = useDeviceStore(s => s.setUseDefaults)
  const micDriver = useDeviceStore(s => s.overview?.micDriver ?? 'missing')
  const installMicDriver = useDeviceStore(s => s.installMicDriver)
  const removeMicDriver = useDeviceStore(s => s.removeMicDriver)
  const removeDevices = useDeviceStore(s => s.removeDevices)
  const existing = useExistingCount()
  const save = useSave()

  return (
    <Group title={GROUP_DEVICES}>
      <Row id="keep-devices" title={KEEP} description={KEEP_HINT}>
        <Switch id="keep-devices" checked={keepDevices} disabled={busy} onChange={on => void save(() => setKeepDevices(on))} />
      </Row>
      <Row
        id="use-defaults"
        title={DEFAULTS}
        // Once they match there is nothing to report, so the line goes back to explaining.
        description={defaultsAreOurs ? DEFAULTS_HINT : `${DEFAULTS_HINT} ${defaultsNow(defaultOutput, defaultInput)}`}
      >
        <Switch id="use-defaults" checked={useDefaults} disabled={busy} onChange={on => void save(() => setUseDefaults(on))} />
      </Row>
      <Row id="mic-driver" title={MIC_DRIVER} description={MIC_DRIVER_HINTS[micDriver]}>
        <div className="flex shrink-0 gap-2">
          {micDriver === 'outdated' && (
            <button type="button" className={btnSecondarySmall} disabled={busy} onClick={() => void save(installMicDriver)}>
              {MIC_DRIVER_UPDATE}
            </button>
          )}
          {micDriver === 'missing' ? (
            <button type="button" className={btnSecondarySmall} disabled={busy} onClick={() => void save(installMicDriver)}>
              {MIC_DRIVER_ADD}
            </button>
          ) : (
            <RemoveButton confirmLabel={MIC_DRIVER_REMOVE_CONFIRM} remove={removeMicDriver} />
          )}
        </div>
      </Row>
      {existing > 0 && (
        <Row id="remove" title={REMOVE_TITLE} description={removeHint(existing)}>
          <RemoveButton confirmLabel={removeConfirm(existing)} remove={removeDevices} done={STATUS_REMOVED} />
        </Row>
      )}
    </Group>
  )
}

type RemoveButtonProps = {
  /** Shown on the second, red state of the button. */
  confirmLabel: string
  remove: () => Promise<void>
  /** Status line after it worked. */
  done?: string
}

/** Removing asks for a second click, so one stray click cannot take a device away. */
function RemoveButton({ confirmLabel, remove, done }: RemoveButtonProps) {
  const busy = useDeviceStore(s => s.busy)
  const setStatus = useAppStore(s => s.setStatus)
  const [confirming, setConfirming] = useState(false)
  const timer = useRef<number | undefined>(undefined)

  useEffect(() => () => window.clearTimeout(timer.current), [])

  const click = useCallback(async () => {
    window.clearTimeout(timer.current)
    if (!confirming) {
      setConfirming(true)
      timer.current = window.setTimeout(() => setConfirming(false), CONFIRM_MS)
      return
    }
    setConfirming(false)
    try {
      await remove()
      if (done) setStatus({ kind: 'ok', text: done })
    } catch (e) {
      setStatus({ kind: 'error', text: errorMessage(e) })
    }
  }, [confirming, remove, done, setStatus])

  return (
    <button
      type="button"
      className={`${confirming ? btnDangerSmall : btnRemoveSmall} shrink-0`}
      onClick={click}
      disabled={busy}
    >
      {confirming ? confirmLabel : REMOVE}
    </button>
  )
}

function AppsGroup() {
  const suggestions = useDeviceStore(s => s.overview?.suggestions ?? true)
  const showQuietApps = useDeviceStore(s => s.overview?.showQuietApps ?? false)
  const busy = useDeviceStore(s => s.busy)
  const setSuggestions = useDeviceStore(s => s.setSuggestions)
  const setShowQuietApps = useDeviceStore(s => s.setShowQuietApps)
  const save = useSave()

  return (
    <Group title={GROUP_APPS}>
      <Row id="suggestions" title={SUGGEST} description={SUGGEST_HINT}>
        <Switch id="suggestions" checked={suggestions} disabled={busy} onChange={on => void save(() => setSuggestions(on))} />
      </Row>
      <Row id="show-quiet-apps" title={QUIET} description={QUIET_HINT}>
        <Switch
          id="show-quiet-apps"
          checked={showQuietApps}
          disabled={busy}
          onChange={on => void save(() => setShowQuietApps(on))}
        />
      </Row>
    </Group>
  )
}

function AppGroup() {
  const startAtLogin = useDeviceStore(s => s.overview?.startAtLogin ?? false)
  const showIn = useDeviceStore(s => s.overview?.showIn ?? 'menu-bar')
  const busy = useDeviceStore(s => s.busy)
  const setStartAtLogin = useDeviceStore(s => s.setStartAtLogin)
  const openUtility = useDeviceStore(s => s.overview?.openUtility ?? true)
  const setOpenUtility = useDeviceStore(s => s.setOpenUtility)
  const sleepWithMac = useDeviceStore(s => s.overview?.sleepWithMac ?? false)
  const setSleepWithMac = useDeviceStore(s => s.setSleepWithMac)
  const setShowIn = useDeviceStore(s => s.setShowIn)
  const save = useSave()

  return (
    <Group title={GROUP_APP}>
      <Row id="start-at-login" title={LOGIN} description={LOGIN_HINT}>
        <Switch id="start-at-login" checked={startAtLogin} disabled={busy} onChange={on => void save(() => setStartAtLogin(on))} />
      </Row>
      <Row id="open-utility" title={OPEN_UTILITY} description={OPEN_UTILITY_HINT}>
        <Switch id="open-utility" checked={openUtility} disabled={busy} onChange={on => void save(() => setOpenUtility(on))} />
      </Row>
      <Row id="show-utility" title={UTILITY} description={UTILITY_HINT}>
        <ShowUtilityButton />
      </Row>
      <Row id="sleep-with-mac" title={SLEEP_WITH_MAC} description={SLEEP_WITH_MAC_HINT}>
        <Switch id="sleep-with-mac" checked={sleepWithMac} disabled={busy} onChange={on => void save(() => setSleepWithMac(on))} />
      </Row>
      <Row id="show-in" title={SHOW_IN} description={SHOW_IN_HINT}>
        <Segmented
          label={SHOW_IN}
          options={PLACES.map(p => PLACE_NAMES[p])}
          value={PLACE_NAMES[showIn]}
          disabled={busy}
          onChange={name => {
            const place = PLACES.find(p => PLACE_NAMES[p] === name)
            if (place) void save(() => setShowIn(place))
          }}
        />
      </Row>
    </Group>
  )
}

function ShowUtilityButton() {
  const notInstalled = useDeviceStore(s => s.overview?.utility === 'notInstalled')
  const save = useSave()
  const [opening, setOpening] = useState(false)

  const open = useCallback(async () => {
    setOpening(true)
    await save(api.showUtility)
    setOpening(false)
  }, [save])

  return (
    <button
      type="button"
      className={`${btnSecondarySmall} shrink-0`}
      title={UTILITY_OPEN_TITLE}
      aria-label={UTILITY_OPEN_TITLE}
      disabled={opening || notInstalled}
      onClick={open}
    >
      {UTILITY_OPEN}
    </button>
  )
}

function DesignGroup() {
  const theme = useDeviceStore(s => s.overview?.theme ?? 'light')
  const liveLevels = useDeviceStore(s => s.overview?.liveLevels ?? true)
  const busy = useDeviceStore(s => s.busy)
  const setDesign = useDeviceStore(s => s.setDesign)
  const save = useSave()

  return (
    <Group title={DESIGN}>
      <Row id="theme" title={THEME}>
        <Segmented
          label={THEME}
          options={THEMES.map(t => THEME_NAMES[t])}
          value={THEME_NAMES[theme]}
          disabled={busy}
          onChange={name => {
            const next = THEMES.find(t => THEME_NAMES[t] === name)
            if (next) void save(() => setDesign(next, liveLevels))
          }}
        />
      </Row>
      <Row id="live-levels" title={LIVE_LEVELS} description={LIVE_LEVELS_HINT}>
        <Switch id="live-levels" checked={liveLevels} disabled={busy} onChange={on => void save(() => setDesign(theme, on))} />
      </Row>
    </Group>
  )
}

function ShowGroup() {
  const utilityOn = useUtilityOn()
  // Its end would wake the desk.
  const asleep = useDeviceStore(s => s.overview?.asleep ?? false)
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
    <Group title={SHOW}>
      <Row id="show" title={SHOW_HINT}>
        <button type="button" className={`${btnSecondarySmall} shrink-0`} onClick={run} disabled={running || !utilityOn || asleep}>
          <Play className="size-3.5" strokeWidth={2} />
          {running ? SHOW_RUNNING : RUN_SHOW}
        </button>
      </Row>
    </Group>
  )
}
