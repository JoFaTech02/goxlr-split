import { switchKnob, switchKnobOff, switchKnobOn, switchTrack, switchTrackOff, switchTrackOn } from '../../lib/ui'

type SwitchProps = {
  id: string
  checked: boolean
  disabled?: boolean
  onChange: (checked: boolean) => void
}

export function Switch({ id, checked, disabled = false, onChange }: SwitchProps) {
  return (
    <button
      id={id}
      type="button"
      role="switch"
      aria-checked={checked}
      aria-labelledby={`${id}-label`}
      disabled={disabled}
      className={`${switchTrack} ${checked ? switchTrackOn : switchTrackOff}`}
      onClick={() => onChange(!checked)}
    >
      <span className={`${switchKnob} ${checked ? switchKnobOn : switchKnobOff}`} />
    </button>
  )
}
