import { segment, segmentOff, segmentOn, segmentOnQuiet, segmentOnStrong, segmentThumb, segmented } from '../../lib/ui'

type SegmentedProps = {
  label: string
  options: string[]
  value: string
  /** The option that means "leave it alone". Selected, it is drawn quietly. */
  quietOption?: string
  disabled?: boolean
  /** Fill the selection with ink, for the one switch that leads the window. */
  strong?: boolean
  onChange: (value: string) => void
}

/** The selection is one thumb that slides between equal segments, like the macOS control. */
export function Segmented({ label, options, value, quietOption, disabled = false, strong = false, onChange }: SegmentedProps) {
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
          className={`${segmentThumb} ${strong ? segmentOnStrong : value === quietOption ? segmentOnQuiet : segmentOn}`}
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
          className={`${segment} ${option !== value ? segmentOff : strong ? 'text-on-view' : 'text-ink'}`}
          onClick={() => option !== value && onChange(option)}
        >
          {option}
        </button>
      ))}
    </div>
  )
}
