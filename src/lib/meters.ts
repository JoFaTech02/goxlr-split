// Live level meters, drawn without React.
//
// Levels arrive about thirty times a second. Sending each one through the store re-rendered
// every card, and a CSS transition plus smoothing on top made the bars trail the sound. Here
// the latest levels sit in a plain map, and one animation-frame loop writes bar widths straight
// to the DOM sixty times a second: up fast but not in one jump, down slowly. A bar that jumped
// to every peak and fell fast twitched. When everything is silent the
// loop stops, so a quiet window costs nothing.

/** The microphone's place in the level map. Apps are keyed by bundle ID. */
export const MIC = '__mic'

/** Where -60 dB is an empty bar and 0 dB a full one. Ears hear in decibels, so bars should too. */
const FLOOR_DB = -60
/** How fast a bar rises: it covers about two thirds of the way to a new peak in this many seconds. */
const RISE_SECONDS = 0.05
/** How fast a bar falls back, as a share of its length per second. */
const FALL_PER_SECOND = 0.9
/** Below this the bar is gone. Keeps a noise floor from flickering at the left edge. */
const GONE = 0.004

const heard = new Map<string, number>()

type Bar = { element: HTMLElement; sources: string[]; span: number; shown: number }
const bars = new Set<Bar>()
let frame: number | undefined
let last = 0

const fill = (level: number) =>
  level <= 0 ? 0 : Math.max(0, Math.min(1, (20 * Math.log10(level) - FLOOR_DB) / -FLOOR_DB))

function tick(now: number) {
  const seconds = Math.min(0.1, (now - last) / 1000)
  last = now
  let moving = false
  for (const bar of bars) {
    const target = fill(Math.max(0, ...bar.sources.map(id => heard.get(id) ?? 0)))
    bar.shown =
      target >= bar.shown
        ? bar.shown + (target - bar.shown) * (1 - Math.exp(-seconds / RISE_SECONDS))
        : Math.max(target, bar.shown - FALL_PER_SECOND * seconds)
    const visible = bar.shown > GONE
    bar.element.style.width = visible ? `${bar.shown * bar.span}%` : '0%'
    moving ||= visible
  }
  frame = moving ? requestAnimationFrame(tick) : undefined
}

function wake() {
  if (frame !== undefined || bars.size === 0) return
  last = performance.now()
  frame = requestAnimationFrame(tick)
}

/** A level was reported. `level` is a linear peak, 0 to 1. */
export function hear(source: string, level: number) {
  heard.set(source, level)
  if (level > 0) wake()
}

/** Everything went quiet at once: live levels were switched off. */
export function silence() {
  heard.clear()
  wake()
}

/**
 * Drives `element`'s width from the loudest of `sources`. `span` is how much of the track the
 * bar may fill, in percent: the fader's position, since a fader at 40% passes no more than 40%.
 * Returns the function that lets go of the element.
 */
export function drive(element: HTMLElement, sources: string[], span: number): () => void {
  const bar: Bar = { element, sources, span, shown: 0 }
  bars.add(bar)
  wake()
  return () => {
    bars.delete(bar)
    element.style.width = '0%'
  }
}
