import { segment, segmentOff, segmentOn, segmentOnQuiet, segmented } from '../../lib/ui'

type SegmentedProps = {
  label: string
  options: string[]
  value: string
  /** The option that means "leave it alone". Selected, it is drawn quietly. */
  quietOption?: string
  disabled?: boolean
  onChange: (value: string) => void
}

export function Segmented({ label, options, value, quietOption, disabled = false, onChange }: SegmentedProps) {
  return (
    <div role="radiogroup" aria-label={label} className={segmented}>
      {options.map(option => (
        <button
          key={option}
          type="button"
          role="radio"
          aria-checked={option === value}
          disabled={disabled}
          className={`${segment} ${option !== value ? segmentOff : option === quietOption ? segmentOnQuiet : segmentOn}`}
          onClick={() => option !== value && onChange(option)}
        >
          {option}
        </button>
      ))}
    </div>
  )
}
