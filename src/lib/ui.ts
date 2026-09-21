const BTN_BASE =
  'inline-flex items-center justify-center gap-1.5 rounded-control font-medium whitespace-nowrap transition-colors disabled:opacity-40 disabled:pointer-events-none'
const BTN = `${BTN_BASE} h-8 px-3 text-body`
/** In a card header or the title bar, beside caption-sized text. */
const BTN_SMALL = `${BTN_BASE} h-7 px-2.5 text-caption`

const PRIMARY = 'bg-accent text-on-accent hover:bg-accent/90 active:bg-accent/80'
const SECONDARY = 'border border-line bg-solid text-ink shadow-float hover:bg-raised-soft active:bg-raised'

export const btnPrimary = `${BTN} ${PRIMARY}`
/** In the 44px title bar, where a full-height button would crowd the window buttons. */
export const btnPrimarySmall = `${BTN_SMALL} ${PRIMARY}`
export const btnSecondary = `${BTN} ${SECONDARY}`
export const btnSecondarySmall = `${BTN_SMALL} ${SECONDARY}`
export const btnGhostSmall = `${BTN_SMALL} border border-line text-ink hover:bg-raised active:bg-line`
/** The second step of a removal: same place, now asking. */
export const btnDangerSmall = `${BTN_SMALL} bg-danger text-on-danger hover:bg-danger/90 active:bg-danger/80`

/** A sheet of glass: see-through white, a bright rim, a soft shadow. */
const GLASS = 'border border-edge bg-surface shadow-glass'
export const panel = `rounded-panel ${GLASS}`
export const cardTitle = 'text-body font-semibold'
export const cardSubtitle = 'text-caption text-ink-muted'
export const label = 'text-caption font-medium text-ink-muted'
export const hint = 'text-caption text-ink-faint'
/** A list that cannot be used right now, dimmed like any disabled control. */
export const dimmed = 'opacity-40'

/** Small rounded tag for a device name. */
export const chip =
  'inline-flex h-6 items-center gap-1 rounded-full border px-2 font-mono text-caption whitespace-nowrap'
export const chipOk = 'border-line bg-solid text-ink'
export const chipProblem = 'border-warning/40 bg-solid text-warning'

/** Status: a coloured dot and a few words on a white pill. The dot carries the state; a tinted pill was harder to read. */
export const pill =
  'inline-flex h-6 min-w-0 items-center gap-2 rounded-full bg-solid px-2.5 text-caption font-medium text-ink shadow-float'

/** One choice out of a few, all visible: the view switch. */
export const segmented = 'inline-flex shrink-0 rounded-control bg-raised p-0.5'
export const segment =
  'h-6 min-w-14 rounded-[6px] px-3 text-caption font-medium transition-colors disabled:pointer-events-none'
export const segmentOn = 'bg-solid text-ink shadow-float'
/** The default choice, selected: present but quiet, so real choices stand out down a list. */
export const segmentOnQuiet = 'bg-raised text-ink'
export const segmentOff = 'text-ink-muted hover:text-ink'

/** On or off, applied at once. */
export const switchTrack =
  'relative h-5 w-9 shrink-0 rounded-full transition-colors disabled:opacity-40 disabled:pointer-events-none'
export const switchTrackOn = 'bg-success'
export const switchTrackOff = 'bg-ink-faint/40'
export const switchKnob =
  'absolute top-0.5 left-0.5 size-4 rounded-full bg-white shadow-float transition-transform'
export const switchKnobOn = 'translate-x-4'
export const switchKnobOff = ''

/** A live level: a thin track with a fill whose width is set inline. */
export const meterTrack = 'h-2 w-full overflow-hidden rounded-full bg-raised'
export const meterFill = 'h-full rounded-full bg-accent transition-[width] duration-100 ease-linear'
/** Where the fader is. No easing: it follows a hand, and easing would read as lag. */
export const faderFill = 'h-full rounded-full'
/** The sound itself. A short ease, so it moves like a meter and not like a strobe. */
/** Its width is written by the meter loop every frame. No CSS transition: that would only add lag. */
export const levelFill = 'rounded-full bg-accent'
/** An output with nothing on it yet says what it is for. */
export const dropHint =
  'grid min-h-16 place-items-center rounded-control border border-dashed border-ink-faint/40 px-2 py-3 text-center text-caption text-ink-faint'
/** Text-only action inside a row, smaller than any button. */
export const linkButton = 'rounded-[4px] text-caption font-medium text-accent underline-offset-2 hover:underline'
export const linkButtonMuted = 'rounded-[4px] text-caption text-ink-muted underline-offset-2 hover:text-ink hover:underline'

/** One channel of the board. */
export const strip = `flex min-h-0 min-w-0 flex-col gap-3 rounded-panel ${GLASS} p-3 transition-colors`
/** A strip that would take the app being dragged. */
export const stripTarget = 'border-accent/60 bg-accent/10'
/** The top of a strip: the name on the fader's display, and the channel under it. */
export const stripName = 'text-title leading-[22px] font-semibold tracking-[-0.01em] wrap-break-word line-clamp-2'
/** Says "muted" from across the room: an amber disc with the icon, beside the channel name. */
export const muteBadge = 'grid size-7 shrink-0 place-items-center rounded-full bg-warning/15 text-warning'
export const stripSub = 'truncate text-caption text-ink-faint'

/** An app sitting on a strip: a small card of its own. Names wrap to two lines rather than clip. */
export const appChip =
  'group flex min-h-8 w-full min-w-0 items-center gap-2 rounded-control bg-solid/80 px-1.5 py-1 text-left shadow-float transition-colors hover:bg-solid active:bg-raised'
/** Behind a dialog. */
export const scrim = 'absolute inset-0 z-20 grid place-items-center overflow-y-auto bg-black/25 p-4'
export const dialog = 'flex w-full max-w-md flex-col gap-4 rounded-dialog bg-solid p-5 shadow-float'
/** A pickable tile: an app, or a fader. The chosen one gets the accent. */
export const tile =
  'flex min-w-0 flex-col items-center gap-1.5 rounded-control border border-transparent px-1.5 py-2.5 text-center transition-colors hover:bg-raised disabled:opacity-40'
export const tileOn = 'border-accent/60 bg-accent/10 hover:bg-accent/10'
export const stepLabel = 'text-caption font-medium text-ink-muted'
export const btnIcon =
  'grid size-7 shrink-0 place-items-center rounded-control text-ink-muted transition-colors hover:bg-raised hover:text-ink'

/** One choice in a short list of big targets. */
export const choice =
  'flex h-11 w-full items-center gap-3 rounded-control bg-raised-soft px-3 text-left transition-colors hover:bg-raised active:bg-line'

/** A row on a strip that is an action, not an app: quiet apps, add app. */
export const stripAction =
  'flex min-h-8 w-full min-w-0 items-center gap-2 rounded-control px-1.5 py-1 text-left text-ink-muted transition-colors hover:bg-raised hover:text-ink'
export const chipName = 'text-body leading-[18px] font-medium wrap-break-word line-clamp-2'
export const ghostChip =
  'flex w-full min-w-0 flex-col gap-1 rounded-control border border-dashed border-ink-faint/50 px-1.5 py-1.5'
/** Placed with position: fixed from the chip's own rectangle, so no scroll area can crop it. */
export const menu = 'fixed z-30 rounded-panel border border-line bg-solid p-1 shadow-float'
export const menuItem =
  'flex h-10 w-full items-center gap-2 rounded-control px-2 text-left transition-colors hover:bg-raised'
