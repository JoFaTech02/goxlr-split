import { Check, TriangleAlert } from 'lucide-react'
import { useCallback, useEffect, useRef, useState } from 'react'
import { ACCEPT_SUGGESTION, DECLINE_SUGGESTION, REASON_TEXT, SYSTEM, appTitle, moveAppTo, suggestionTitle } from '../../lib/text'
import type { AppRow, MixerChannel } from '../../lib/types'
import { appChip, chipName, ghostChip, linkButton, linkButtonMuted, menu, menuItem } from '../../lib/ui'
import { useAppStore } from '../../stores/appStore'

const DRAG_TYPE = 'text/plain'

type MenuPlace = { left: number; top: number; width: number }
/** Must match the menu item height and menu padding in lib/ui.ts. */
const MENU_ROW_PX = 40
const MENU_PADDING_PX = 8
const MENU_GAP_PX = 4
const MENU_MIN_WIDTH_PX = 150

export function AppIcon({ app, size = 'size-5' }: { app: Pick<AppRow, 'icon' | 'name' | 'running'>; size?: string }) {
  if (app.icon) {
    return (
      <img
        src={`data:image/png;base64,${app.icon}`}
        alt=""
        className={`${size} shrink-0 ${app.running ? '' : 'opacity-50 grayscale'}`}
        draggable={false}
      />
    )
  }
  return (
    <span
      className={`${size} grid shrink-0 place-items-center rounded-[5px] bg-raised text-[10px] font-semibold text-ink-muted`}
    >
      {app.name.charAt(0).toUpperCase()}
    </span>
  )
}

type AppChipProps = {
  app: AppRow
  outputs: MixerChannel[]
  disabled: boolean
  onMove: (app: AppRow, channel: string) => void
}

/** An app on its strip. Drag it to another strip, or click it for the list. */
export function AppChip({ app, outputs, disabled, onMove }: AppChipProps) {
  const setDragging = useAppStore(s => s.setDragging)
  // Where the menu goes, in window coordinates, or null while it is closed. It is drawn with
  // position: fixed so the card's scroll area cannot crop it, which is what cut it off before.
  const [menuAt, setMenuAt] = useState<MenuPlace | null>(null)
  const open = menuAt !== null
  const root = useRef<HTMLDivElement>(null)
  const button = useRef<HTMLButtonElement>(null)
  const routed = app.channel !== SYSTEM

  useEffect(() => {
    if (!open) return
    const close = (e: MouseEvent | KeyboardEvent) => {
      if (e instanceof KeyboardEvent ? e.key === 'Escape' : !root.current?.contains(e.target as Node)) setMenuAt(null)
    }
    // It is pinned to where the chip was. If the chip moves, the menu goes.
    const dismiss = () => setMenuAt(null)
    window.addEventListener('mousedown', close)
    window.addEventListener('keydown', close)
    window.addEventListener('resize', dismiss)
    window.addEventListener('scroll', dismiss, true)
    return () => {
      window.removeEventListener('mousedown', close)
      window.removeEventListener('keydown', close)
      window.removeEventListener('resize', dismiss)
      window.removeEventListener('scroll', dismiss, true)
    }
  }, [open])

  const toggleMenu = useCallback(() => {
    if (open || !button.current) return setMenuAt(null)
    const chip = button.current.getBoundingClientRect()
    const height = outputs.length * MENU_ROW_PX + MENU_PADDING_PX
    // Below the chip when there is room, above it when there is not.
    const below = chip.bottom + MENU_GAP_PX + height <= window.innerHeight - MENU_GAP_PX
    setMenuAt({
      left: chip.left,
      width: Math.max(chip.width, MENU_MIN_WIDTH_PX),
      top: below ? chip.bottom + MENU_GAP_PX : Math.max(MENU_GAP_PX, chip.top - MENU_GAP_PX - height),
    })
  }, [open, outputs.length])

  const choose = useCallback(
    (channel: string) => {
      setMenuAt(null)
      if (channel !== app.channel) onMove(app, channel)
    },
    [app, onMove],
  )

  return (
    <div ref={root} className="relative">
      <button
        ref={button}
        type="button"
        className={appChip}
        title={app.error ?? appTitle(app.name, app.channel, app.running, app.active, routed)}
        aria-haspopup="menu"
        aria-expanded={open}
        disabled={disabled}
        draggable={!disabled}
        onDragStart={e => {
          e.dataTransfer.setData(DRAG_TYPE, app.bundleId)
          e.dataTransfer.effectAllowed = 'move'
          setDragging(app.bundleId)
        }}
        onDragEnd={() => setDragging(null)}
        onClick={toggleMenu}
      >
        <AppIcon app={app} />
        <span className={`${chipName} min-w-0 flex-1 ${app.running ? 'text-ink' : 'text-ink-muted'}`}>{app.name}</span>
        {app.error && <TriangleAlert className="size-3.5 shrink-0 text-warning" strokeWidth={1.75} />}
      </button>

      {menuAt && (
        <div role="menu" aria-label={moveAppTo(app.name)} className={menu} style={menuAt}>
          {outputs.map(o => (
            <button key={o.channel} type="button" role="menuitemradio" aria-checked={o.channel === app.channel} className={menuItem} onClick={() => choose(o.channel)}>
              <Check className={`size-3.5 shrink-0 ${o.channel === app.channel ? 'text-accent' : 'invisible'}`} strokeWidth={2.25} />
              <span className="flex min-w-0 flex-col">
                <span className="truncate text-body leading-[18px] font-medium">{o.faderName ?? o.channel}</span>
                {o.faderName && o.faderName !== o.channel && (
                  <span className="truncate text-caption text-ink-faint">{o.channel}</span>
                )}
              </span>
            </button>
          ))}
        </div>
      )}
    </div>
  )
}

type GhostChipProps = {
  app: AppRow
  channel: string
  disabled: boolean
  onAccept: (app: AppRow, channel: string) => void
  onDecline: (app: AppRow) => void
}

/** A suggestion, drawn as a dashed outline on the strip it proposes. Never applied unasked. */
export function GhostChip({ app, channel, disabled, onAccept, onDecline }: GhostChipProps) {
  const reason = app.suggestionReason ? REASON_TEXT[app.suggestionReason] : null
  return (
    <div className={ghostChip} title={suggestionTitle(app.name, channel)}>
      <span className="flex min-w-0 items-center gap-2">
        <AppIcon app={{ ...app, running: false }} />
        <span className={`${chipName} min-w-0 flex-1 text-ink-muted`}>{app.name}?</span>
      </span>
      {reason && <span className="pl-7 text-caption text-ink-faint">{reason}</span>}
      <span className="flex items-center gap-2.5 pl-7">
        <button type="button" className={linkButton} disabled={disabled} onClick={() => onAccept(app, channel)}>
          {ACCEPT_SUGGESTION}
        </button>
        <button type="button" className={linkButtonMuted} disabled={disabled} onClick={() => onDecline(app)}>
          {DECLINE_SUGGESTION}
        </button>
      </span>
    </div>
  )
}

export { DRAG_TYPE }
