import { WAKE, WAKING } from '../../lib/text'
import { btnPrimary } from '../../lib/ui'

const word = 'col-start-1 row-start-1 flex items-center justify-center'

/** Goes quiet once pressed, and says that the desk is on its way. Never dimmed: that would read as "not now". */
export function WakeButton({ waking, busy, onClick }: { waking: boolean; busy: boolean; onClick: () => void }) {
  return (
    <button
      type="button"
      // Wide enough for both words. It only eases on the way up; back to sleep it is simply there again.
      className={`${btnPrimary} min-w-24 ${waking ? 'pointer-events-none bg-raised! text-ink! duration-400 ease-out' : ''}`}
      onClick={onClick}
      disabled={busy && !waking}
      aria-disabled={waking}
      aria-label={waking ? WAKING : WAKE}
    >
      {/* One word is gone before the next one comes, so they are never read on top of each other. */}
      <span className="grid" aria-hidden>
        <span className={`${word} ${waking ? 'opacity-0 transition-opacity duration-150 ease-in' : ''}`}>{WAKE}</span>
        <span className={`${word} ${waking ? 'transition-opacity delay-150 duration-250 ease-out' : 'opacity-0'}`}>
          {WAKING}
        </span>
      </span>
    </button>
  )
}
