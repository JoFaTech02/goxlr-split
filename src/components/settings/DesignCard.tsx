import { useCallback } from 'react'
import { errorMessage } from '../../lib/api'
import {
  DESIGN,
  LIVE_LEVELS,
  LIVE_LEVELS_HINT,
  PLACE_NAMES,
  SHOW_IN,
  THEME,
  THEME_NAMES,
} from '../../lib/text'
import type { Place, Theme } from '../../lib/types'
import { hint, panel } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import { Card } from '../ui/Card'
import { Segmented } from '../ui/Segmented'
import { Switch } from '../ui/Switch'

const THEMES = Object.keys(THEME_NAMES) as Theme[]
const PLACES = Object.keys(PLACE_NAMES) as Place[]

/** How the window looks. Every change applies at once. */
export function DesignCard() {
  const theme = useDeviceStore(s => s.overview?.theme ?? 'light')
  const liveLevels = useDeviceStore(s => s.overview?.liveLevels ?? true)
  const busy = useDeviceStore(s => s.busy)
  const showIn = useDeviceStore(s => s.overview?.showIn ?? 'menu-bar')
  const setDesign = useDeviceStore(s => s.setDesign)
  const setShowIn = useDeviceStore(s => s.setShowIn)
  const setStatus = useAppStore(s => s.setStatus)

  const save = useCallback(
    async (next: { theme?: Theme; liveLevels?: boolean }) => {
      try {
        await setDesign(next.theme ?? theme, next.liveLevels ?? liveLevels)
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [theme, liveLevels, setDesign, setStatus],
  )

  const place = useCallback(
    async (next: Place | undefined) => {
      if (!next) return
      try {
        await setShowIn(next)
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [setShowIn, setStatus],
  )

  return (
    <Card title={DESIGN}>
      <div className={`${panel} divide-y divide-line`}>
        <div className="flex items-center justify-between gap-4 px-3 py-2.5">
          <span className="text-body font-medium">{THEME}</span>
          <Segmented
            label={THEME}
            options={THEMES.map(t => THEME_NAMES[t])}
            value={THEME_NAMES[theme]}
            disabled={busy}
            onChange={name => void save({ theme: THEMES.find(t => THEME_NAMES[t] === name) })}
          />
        </div>
        <div className="flex items-center justify-between gap-4 px-3 py-2.5">
          <span className="text-body font-medium">{SHOW_IN}</span>
          <Segmented
            label={SHOW_IN}
            options={PLACES.map(p => PLACE_NAMES[p])}
            value={PLACE_NAMES[showIn]}
            disabled={busy}
            onChange={name => void place(PLACES.find(p => PLACE_NAMES[p] === name))}
          />
        </div>
        <div className="flex items-center gap-4 px-3 py-2.5">
          <div className="flex min-w-0 flex-1 flex-col">
            <span id="live-levels-label" className="text-body font-medium">
              {LIVE_LEVELS}
            </span>
            <span className={hint}>{LIVE_LEVELS_HINT}</span>
          </div>
          <Switch id="live-levels" checked={liveLevels} disabled={busy} onChange={on => void save({ liveLevels: on })} />
        </div>
      </div>
    </Card>
  )
}
