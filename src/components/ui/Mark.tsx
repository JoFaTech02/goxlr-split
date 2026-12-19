import { Check } from 'lucide-react'

/** Done or failed, said by a filled disc you can read from across the room. */
export function Mark({ kind, size = 'md' }: { kind: 'done' | 'error'; size?: 'md' | 'lg' }) {
  const box = size === 'lg' ? 'size-7' : 'size-6'
  const icon = size === 'lg' ? 'size-4' : 'size-3.5'
  if (kind === 'done') {
    return (
      <span aria-hidden="true" className={`${box} grid shrink-0 place-items-center rounded-full bg-success text-on-success`}>
        <Check className={icon} strokeWidth={3} />
      </span>
    )
  }
  return (
    <span aria-hidden="true" className={`${box} grid shrink-0 place-items-center rounded-full bg-danger text-on-danger`}>
      <span className="text-[15px] leading-none font-bold">!</span>
    </span>
  )
}
