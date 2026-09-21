import { useCallback } from 'react'
import { errorMessage } from '../../lib/api'
import {
  DEFAULTS,
  DEFAULTS_HINT,
  KEEP,
  KEEP_HINT,
  LOGIN,
  LOGIN_HINT,
  QUIET,
  QUIET_HINT,
  SETTINGS,
  SUGGEST,
  SUGGEST_HINT,
  defaultsNow,
} from '../../lib/text'
import { hint, panel } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'
import { useDeviceStore } from '../../stores/deviceStore'
import { Card } from '../ui/Card'
import { Switch } from '../ui/Switch'

export function SettingsCard() {
  const keepDevices = useDeviceStore(s => s.overview?.keepDevices ?? false)
  const useDefaults = useDeviceStore(s => s.overview?.useDefaults ?? false)
  const startAtLogin = useDeviceStore(s => s.overview?.startAtLogin ?? false)
  const suggestions = useDeviceStore(s => s.overview?.suggestions ?? true)
  const showQuietApps = useDeviceStore(s => s.overview?.showQuietApps ?? false)
  const setSuggestions = useDeviceStore(s => s.setSuggestions)
  const setShowQuietApps = useDeviceStore(s => s.setShowQuietApps)
  const defaultOutput = useDeviceStore(s => s.overview?.status.defaultOutput ?? null)
  const defaultInput = useDeviceStore(s => s.overview?.status.defaultInput ?? null)
  const defaultsAreOurs = useDeviceStore(s => s.overview?.status.defaultsAreOurs ?? false)
  const busy = useDeviceStore(s => s.busy)
  const setKeepDevices = useDeviceStore(s => s.setKeepDevices)
  const setUseDefaults = useDeviceStore(s => s.setUseDefaults)
  const setStartAtLogin = useDeviceStore(s => s.setStartAtLogin)
  const setStatus = useAppStore(s => s.setStatus)

  const save = useCallback(
    async (change: () => Promise<void>) => {
      try {
        await change()
      } catch (e) {
        setStatus({ kind: 'error', text: errorMessage(e) })
      }
    },
    [setStatus],
  )

  return (
    <Card title={SETTINGS}>
      <div className={`${panel} divide-y divide-line`}>
        <Setting
          id="use-defaults"
          title={DEFAULTS}
          // Once they match there is nothing to report, so the line goes back to explaining.
          description={defaultsAreOurs ? DEFAULTS_HINT : `${DEFAULTS_HINT} ${defaultsNow(defaultOutput, defaultInput)}`}
          checked={useDefaults}
          disabled={busy}
          onChange={checked => void save(() => setUseDefaults(checked))}
        />
        <Setting
          id="keep-devices"
          title={KEEP}
          description={KEEP_HINT}
          checked={keepDevices}
          disabled={busy}
          onChange={checked => void save(() => setKeepDevices(checked))}
        />
        <Setting
          id="suggestions"
          title={SUGGEST}
          description={SUGGEST_HINT}
          checked={suggestions}
          disabled={busy}
          onChange={checked => void save(() => setSuggestions(checked))}
        />
        <Setting
          id="show-quiet-apps"
          title={QUIET}
          description={QUIET_HINT}
          checked={showQuietApps}
          disabled={busy}
          onChange={checked => void save(() => setShowQuietApps(checked))}
        />
        <Setting
          id="start-at-login"
          title={LOGIN}
          description={LOGIN_HINT}
          checked={startAtLogin}
          disabled={busy}
          onChange={checked => void save(() => setStartAtLogin(checked))}
        />
      </div>
    </Card>
  )
}

type SettingProps = {
  id: string
  title: string
  description: string
  checked: boolean
  disabled: boolean
  onChange: (checked: boolean) => void
}

function Setting({ id, title, description, checked, disabled, onChange }: SettingProps) {
  return (
    <div className="flex items-center gap-4 px-3 py-2.5">
      <div className="flex min-w-0 flex-1 flex-col">
        <span id={`${id}-label`} className="text-body font-medium">
          {title}
        </span>
        <span className={hint}>{description}</span>
      </div>
      <Switch id={id} checked={checked} disabled={disabled} onChange={onChange} />
    </div>
  )
}
