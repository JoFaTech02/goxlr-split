import { segment, segmentOff, segmentOn, segmentOnQuiet, segmentThumb, segmented } from '../../lib/ui'

type SegmentedProps = {
  label: string
  options: string[]
  value: string
  /** The option that means "leave it alone". Selected, it is drawn quietly. */
  quietOption?: string
  disabled?: boolean
  onChange: (value: string) => void
}

/** The selection is one thumb that slides between equal segments, like the macOS control. */
export function Segmented({ label, options, value, quietOption, disabled = false, onChange }: SegmentedProps) {
  const index = options.indexOf(value)
  return (
    <div
      role="radiogroup"
      aria-label={label}
      className={segmented}
      style={{ gridTemplateColumns: `repeat(${options.length}, minmax(0, 1fr))` }}
    >
      {index >= 0 && (
        <span
          aria-hidden="true"
          className={`${segmentThumb} ${value === quietOption ? segmentOnQuiet : segmentOn}`}
          style={{ width: `calc((100% - 4px) / ${options.length})`, transform: `translateX(${index * 100}%)` }}
        />
      )}
      {options.map(option => (
        <button
          key={option}
          type="button"
          role="radio"
          aria-checked={option === value}
          disabled={disabled}
          className={`${segment} ${option === value ? 'text-ink' : segmentOff}`}
          onClick={() => option !== value && onChange(option)}
        >
          {option}
        </button>
      ))}
    </div>
  )
}
