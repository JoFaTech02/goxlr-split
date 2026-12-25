/** Where each star is, how far its points reach, and when it starts. Out of step, so the sky never
 *  blinks as one. */
const STARS = [
  { x: 17.4, y: 6.6, reach: 2.6, delay: '0s' },
  { x: 22.4, y: 2.4, reach: 1.7, delay: '-2.1s' },
  { x: 24.4, y: 8.2, reach: 1.3, delay: '-3.6s' },
]

const star = (x: number, y: number, r: number) =>
  `M${x} ${y - r}Q${x} ${y} ${x + r} ${y}Q${x} ${y} ${x} ${y + r}Q${x} ${y} ${x - r} ${y}Q${x} ${y} ${x} ${y - r}Z`

/** Lucide's moon with stars that come and go, for a desk that sleeps. */
export function NightSky({ className, strokeWidth }: { className?: string; strokeWidth?: number }) {
  return (
    <svg viewBox="0 0 24 24" fill="none" aria-hidden className={`overflow-visible ${className ?? ''}`}>
      <path
        d="M20.985 12.486a9 9 0 1 1-9.473-9.472c.405-.022.617.46.402.803a6 6 0 0 0 8.268 8.268c.344-.215.825-.004.803.401"
        stroke="currentColor"
        strokeWidth={strokeWidth}
        strokeLinecap="round"
        strokeLinejoin="round"
      />
      {STARS.map(({ x, y, reach, delay }) => (
        <path key={x} className="twinkle" d={star(x, y, reach)} fill="currentColor" style={{ animationDelay: delay }} />
      ))}
    </svg>
  )
}
