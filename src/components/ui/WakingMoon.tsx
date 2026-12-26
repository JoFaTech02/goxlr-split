import { useLayoutEffect, useRef } from 'react'
import { useDeviceStore } from '../../stores/deviceStore'

const WAKE_MS = 1200
/** Lucide's moon is a circle with a round bite out of it, towards the top right. Its sun is a small circle with rays. */
const MOON = 9
const SUN = 4
const BITE = 6
const BITE_AT = Math.hypot(5, 5)
const RAYS = Array.from({ length: 8 }, (_, i) => (i * Math.PI) / 4)
const RAY_FROM = 8
const RAY_LENGTH = 2

const ease = (t: number) => (t < 0.5 ? 4 * t ** 3 : 1 - (2 - 2 * t) ** 3 / 2)
/** How far along one part is, when it only runs from `from` to `to` of the whole. */
const part = (t: number, from: number, to: number) => ease(Math.min(1, Math.max(0, (t - from) / (to - from))))

/** The moon, at 0, to the sun, at 1: the bite slides out, the circle draws in and the rays grow. */
function shape(t: number): string {
  const r = MOON + (SUN - MOON) * part(t, 0.25, 0.75)
  const away = BITE_AT + (MOON + BITE - BITE_AT) * part(t, 0, 0.55)
  let path: string
  if (away >= r + BITE) {
    path = `M${12 - r} 12a${r} ${r} 0 1 0 ${2 * r} 0a${r} ${r} 0 1 0 ${-2 * r} 0Z`
  } else {
    // Where the two circles cross, along the diagonal and out to each side of it.
    const along = (away ** 2 + r ** 2 - BITE ** 2) / (2 * away)
    const side = Math.sqrt(Math.max(0, r ** 2 - along ** 2))
    const at = (s: number) => `${12 + (along + s) * Math.SQRT1_2} ${12 + (s - along) * Math.SQRT1_2}`
    path = `M${at(side)}A${r} ${r} 0 1 1 ${at(-side)}A${BITE} ${BITE} 0 ${along > away ? 1 : 0} 0 ${at(side)}Z`
  }
  RAYS.forEach((angle, i) => {
    const length = RAY_LENGTH * part(t, 0.55 + i * 0.025, 0.8 + i * 0.025)
    if (length === 0) return
    const [x, y] = [Math.sin(angle), -Math.cos(angle)]
    path += `M${12 + x * RAY_FROM} ${12 + y * RAY_FROM}l${x * length} ${y * length}`
  })
  return path
}

/** A still moon while the desk sleeps. Once Wake is pressed it turns into the sun, and stays that way as the card goes. */
export function WakingMoon({ className, strokeWidth }: { className?: string; strokeWidth?: number }) {
  const sun = useDeviceStore(s => s.waking || !s.overview?.asleep)
  const line = useRef<SVGPathElement>(null)

  useLayoutEffect(() => {
    const draw = (t: number) => line.current?.setAttribute('d', shape(t))
    if (!sun) return draw(0)
    if (window.matchMedia('(prefers-reduced-motion: reduce)').matches) return draw(1)
    const start = performance.now()
    let frame = 0
    const step = (now: number) => {
      const t = Math.min(1, Math.max(0, (now - start) / WAKE_MS))
      draw(t)
      if (t < 1) frame = requestAnimationFrame(step)
    }
    frame = requestAnimationFrame(step)
    return () => cancelAnimationFrame(frame)
  }, [sun])

  return (
    <svg
      viewBox="0 0 24 24"
      fill="none"
      stroke="currentColor"
      strokeWidth={strokeWidth}
      strokeLinecap="round"
      strokeLinejoin="round"
      aria-hidden
      className={className}
    >
      <path ref={line} />
    </svg>
  )
}
